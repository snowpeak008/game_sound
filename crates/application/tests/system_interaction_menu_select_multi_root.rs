use std::collections::HashSet;

use timbre_application::{
    PolymerDimpleMenuSelectRootRenderer, PorcelainPointMenuSelectRootRenderer,
    RasterLogicMenuSelectRootRenderer, SystemInteractionCandidateDecisionConfidence,
    SystemInteractionCandidatePipeline, SystemInteractionCandidateQualityTier,
    SystemInteractionEventScoreV1, SystemInteractionRootAnchorHumanReviewV1,
    SystemInteractionRootAnchorReviewPackV1, SystemInteractionRootAnchorReviewTargetV1,
    SystemInteractionRootComparisonHumanReviewItemV1, SystemInteractionRootComparisonHumanReviewV1,
    SystemInteractionRootComparisonPairRelationship, SystemInteractionRootComparisonPairReviewV1,
    SystemInteractionRootComparisonReviewPackV1, SystemInteractionScoreDrivenRendererPort,
    system_interaction_batch72_causal_audibility_registry_sha256,
    system_interaction_causal_audibility_registry_sha256,
};

const POLYMER_SCORE: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-score.polymer-dimple-menu-item-selected-root.v1.json"
);
const PORCELAIN_SCORE: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-score.porcelain-point-menu-item-selected-root.v1.json"
);
const RASTER_SCORE: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-score.raster-logic-menu-item-selected-root.v1.json"
);

fn build_root<R: SystemInteractionScoreDrivenRendererPort>(
    renderer: R,
    score_json: &str,
    binding_id: &str,
) -> SystemInteractionRootAnchorReviewPackV1 {
    let score = SystemInteractionEventScoreV1::parse_json(score_json).expect("registered score");
    let outcome = SystemInteractionCandidatePipeline::new(renderer)
        .execute_root_anchor(&score)
        .expect("root preflight");
    assert!(outcome.receipt().passed, "{:?}", outcome.receipt());
    assert!(outcome.receipt().review_pack_allowed);
    assert!(outcome.receipt().causal_phase_legibility_passed);
    assert!(outcome.receipt().causal_radiation_passed);
    SystemInteractionRootAnchorReviewPackV1::build(
        SystemInteractionRootAnchorReviewTargetV1::registered_for(binding_id)
            .expect("registered root target"),
        outcome
            .into_review_candidate()
            .expect("machine-approved root"),
    )
    .expect("strict root pack")
}

fn build_three() -> [SystemInteractionRootAnchorReviewPackV1; 3] {
    [
        build_root(
            PolymerDimpleMenuSelectRootRenderer,
            POLYMER_SCORE,
            "polymer_dimple_menu_item_selected_root_to_select_v1",
        ),
        build_root(
            PorcelainPointMenuSelectRootRenderer,
            PORCELAIN_SCORE,
            "porcelain_point_menu_item_selected_root_to_select_v1",
        ),
        build_root(
            RasterLogicMenuSelectRootRenderer,
            RASTER_SCORE,
            "raster_logic_menu_item_selected_root_to_select_v1",
        ),
    ]
}

fn root_review(
    pack: &SystemInteractionRootAnchorReviewPackV1,
) -> SystemInteractionRootAnchorHumanReviewV1 {
    let manifest = pack.manifest();
    SystemInteractionRootAnchorHumanReviewV1 {
        contract: "timbre_system_interaction_root_anchor_human_review_v1".to_owned(),
        review_id: "root_review_01".to_owned(),
        reviewer_id: "human_reviewer".to_owned(),
        reviewed_at_utc: "2026-08-23T14:00:00.000Z".to_owned(),
        package_id: manifest.package_id.clone(),
        package_sha256: manifest.package_sha256.clone(),
        slot_id: manifest.item.slot_id.clone(),
        score_sha256: manifest.item.score_sha256.clone(),
        wav_sha256: manifest.item.wav_sha256.clone(),
        preflight_receipt_sha256: manifest.item.preflight_receipt_sha256.clone(),
        root_target: manifest.root_target.clone(),
        event_clarity: true,
        causal_coherence: true,
        theme_identity_clear: true,
        comfort: true,
        repetition_suitable: true,
        production_usable: true,
        quality_tier: SystemInteractionCandidateQualityTier::Solid,
        decision_confidence: SystemInteractionCandidateDecisionConfidence::High,
        notes: "strict fixture".to_owned(),
        human_review_complete: true,
        production_qualification_granted: false,
    }
}

#[test]
fn batch72_three_independent_root_engines_pass_and_build_one_comparison() {
    let comparison =
        SystemInteractionRootComparisonReviewPackV1::build(build_three()).expect("comparison");
    assert_eq!(comparison.manifest().items.len(), 3);
    assert_eq!(comparison.manifest().event_id, "menu_item_selected");
    assert_eq!(comparison.manifest().catalog_slot_id, "select");
    assert!(!comparison.manifest().production_reachable);

    let score_hashes = comparison
        .manifest()
        .items
        .iter()
        .map(|item| item.root_pack.item.score_sha256.as_str())
        .collect::<HashSet<_>>();
    let wav_hashes = comparison
        .manifest()
        .items
        .iter()
        .map(|item| item.root_pack.item.wav_sha256.as_str())
        .collect::<HashSet<_>>();
    let engine_hashes = comparison
        .root_packs()
        .iter()
        .map(|pack| pack.receipt().engine_source_sha256.as_deref().unwrap())
        .collect::<HashSet<_>>();
    assert_eq!(score_hashes.len(), 3);
    assert_eq!(wav_hashes.len(), 3);
    assert_eq!(engine_hashes.len(), 3);
    let batch72_registry_sha256 = system_interaction_batch72_causal_audibility_registry_sha256();
    assert_eq!(
        batch72_registry_sha256,
        "7940bcb33ff58fa3aa9079ab25d6e3ecc42f689722ded1085476b09d851cd134"
    );
    assert!(comparison.root_packs().iter().all(|pack| {
        pack.receipt().causal_audibility_registry_sha256.as_deref()
            == Some(batch72_registry_sha256.as_str())
    }));
    for item in &comparison.manifest().items {
        let bytes = comparison
            .read_audio(&comparison.manifest().package_sha256, &item.review_item_id)
            .expect("bound comparison audio");
        assert!(!bytes.is_empty());
    }
}

#[test]
fn batch72_rerender_is_byte_deterministic_and_batch71_registry_stays_frozen() {
    let first = build_three();
    let second = build_three();
    for (left, right) in first.iter().zip(&second) {
        let left_audio = left
            .read_audio(
                &left.manifest().package_sha256,
                &left.manifest().item.slot_id,
            )
            .unwrap();
        let right_audio = right
            .read_audio(
                &right.manifest().package_sha256,
                &right.manifest().item.slot_id,
            )
            .unwrap();
        assert_eq!(left_audio, right_audio);
        assert_eq!(left.manifest(), right.manifest());
    }
    assert_eq!(
        system_interaction_causal_audibility_registry_sha256(),
        "bf65d1aa86b272314c919c6daf1564294c5ea8c8be2a0238905d775e2d096a8d"
    );
}

#[test]
fn comparison_rejects_duplicate_root_implementation() {
    let duplicate = [
        build_root(
            PolymerDimpleMenuSelectRootRenderer,
            POLYMER_SCORE,
            "polymer_dimple_menu_item_selected_root_to_select_v1",
        ),
        build_root(
            PolymerDimpleMenuSelectRootRenderer,
            POLYMER_SCORE,
            "polymer_dimple_menu_item_selected_root_to_select_v1",
        ),
        build_root(
            RasterLogicMenuSelectRootRenderer,
            RASTER_SCORE,
            "raster_logic_menu_item_selected_root_to_select_v1",
        ),
    ];
    assert!(SystemInteractionRootComparisonReviewPackV1::build(duplicate).is_err());
}

#[test]
fn root_architecture_gate_rejects_a_false_continuous_state_transfer() {
    let mut score = SystemInteractionEventScoreV1::parse_json(PORCELAIN_SCORE).unwrap();
    score.phases[1].state_model_id = Some("unrelated_plate_state".to_owned());
    let outcome = SystemInteractionCandidatePipeline::new(PorcelainPointMenuSelectRootRenderer)
        .execute_root_anchor(&score)
        .expect("blocked outcome");
    assert!(!outcome.receipt().passed);
    assert!(
        outcome
            .receipt()
            .error_codes
            .contains(&"continuous_energy_state_mismatch".to_owned())
    );
}

#[test]
fn comparison_human_review_binds_every_nested_root_pack_and_pair() {
    let comparison =
        SystemInteractionRootComparisonReviewPackV1::build(build_three()).expect("comparison");
    let reviews = comparison
        .root_packs()
        .iter()
        .zip(["style_a", "style_b", "style_c"])
        .enumerate()
        .map(
            |(index, (pack, review_item_id))| SystemInteractionRootComparisonHumanReviewItemV1 {
                review_item_id: review_item_id.to_owned(),
                root_review: {
                    let mut review = root_review(pack);
                    review.review_id = format!("root_review_{:02}", index + 1);
                    review
                },
            },
        )
        .collect();
    let pairs = [
        ("style_a", "style_b"),
        ("style_a", "style_c"),
        ("style_b", "style_c"),
    ]
    .into_iter()
    .map(
        |(left, right)| SystemInteractionRootComparisonPairReviewV1 {
            left_review_item_id: left.to_owned(),
            right_review_item_id: right.to_owned(),
            relationship: SystemInteractionRootComparisonPairRelationship::Independent,
            notes: String::new(),
        },
    )
    .collect();
    let mut response = SystemInteractionRootComparisonHumanReviewV1 {
        contract: "timbre_system_interaction_root_comparison_human_review_v1".to_owned(),
        review_id: "root_comparison_review_01".to_owned(),
        reviewer_id: "human_reviewer".to_owned(),
        reviewed_at_utc: "2026-08-23T14:00:00.000Z".to_owned(),
        package_id: comparison.manifest().package_id.clone(),
        package_sha256: comparison.manifest().package_sha256.clone(),
        reviews,
        same_family_pairs: pairs,
        human_review_complete: true,
        production_qualification_granted: false,
    };
    comparison
        .validate_human_review(&response)
        .expect("strict comparison response");
    let original_time = response.reviews[1].root_review.reviewed_at_utc.clone();
    response.reviews[1].root_review.reviewed_at_utc = "2026-08-23T14:00:01.000Z".to_owned();
    assert!(comparison.validate_human_review(&response).is_err());
    response.reviews[1].root_review.reviewed_at_utc = original_time;
    response.reviews[1].root_review.review_id = response.reviews[0].root_review.review_id.clone();
    assert!(comparison.validate_human_review(&response).is_err());
    response.reviews[1].root_review.review_id = "root_review_02".to_owned();
    response.reviews[1].root_review.wav_sha256 = "0".repeat(64);
    assert!(comparison.validate_human_review(&response).is_err());
    response.reviews[1].root_review.wav_sha256 = comparison.root_packs()[1]
        .manifest()
        .item
        .wav_sha256
        .clone();
    response.reviewed_at_utc = "xxxx-xx-xxTxx:xx:xxZ".to_owned();
    for review in &mut response.reviews {
        review.root_review.reviewed_at_utc = response.reviewed_at_utc.clone();
    }
    assert!(comparison.validate_human_review(&response).is_err());
}
