use timbre_application::{
    ChipRetroMenuSelectRootRenderer, SystemInteractionCandidateDecisionConfidence,
    SystemInteractionCandidatePipeline, SystemInteractionCandidateQualityTier,
    SystemInteractionEventScoreV1, SystemInteractionGateDatasetRegistryV1,
    SystemInteractionRootAnchorHumanReviewV1, SystemInteractionRootAnchorReviewPackV1,
    SystemInteractionRootAnchorReviewTargetV1,
};

fn score() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../schemas/sfx/qualification/system-interaction-event-score.chip-retro-menu-item-selected-root.v1.json"
    ))
    .expect("registered chip-retro root score")
}

#[test]
fn chip_retro_root_anchor_passes_without_a_borrowed_audio_anchor() {
    let score = score();
    let outcome = SystemInteractionCandidatePipeline::new(ChipRetroMenuSelectRootRenderer)
        .execute_root_anchor(&score)
        .expect("root machine preflight");
    assert!(outcome.receipt().passed, "{:?}", outcome.receipt());
    assert!(outcome.receipt().review_pack_allowed);
    assert!(outcome.receipt().causal_phase_legibility_passed);
    assert!(outcome.receipt().causal_radiation_passed);
    let pack = SystemInteractionRootAnchorReviewPackV1::build(
        SystemInteractionRootAnchorReviewTargetV1::registered().expect("registered target"),
        outcome
            .into_review_candidate()
            .expect("approved root candidate"),
    )
    .expect("strict root review pack");
    assert_eq!(pack.manifest().root_target.slot_id, "select");
    assert_eq!(pack.manifest().root_target.theme_id, "chip_retro");
    assert!(!pack.manifest().production_reachable);
    assert!(!pack.read_audio("0", "candidate_01").is_ok());
    assert!(
        pack.read_audio(&pack.manifest().package_sha256, "candidate_01")
            .is_ok()
    );
}

#[test]
fn saved_root_anchor_rejection_strictly_decodes_and_closes_to_the_exact_pack() {
    let score = score();
    let outcome = SystemInteractionCandidatePipeline::new(ChipRetroMenuSelectRootRenderer)
        .execute_root_anchor(&score)
        .expect("root machine preflight");
    let pack = SystemInteractionRootAnchorReviewPackV1::build(
        SystemInteractionRootAnchorReviewTargetV1::registered().expect("registered target"),
        outcome
            .into_review_candidate()
            .expect("approved root candidate"),
    )
    .expect("strict root review pack");
    let response: SystemInteractionRootAnchorHumanReviewV1 = serde_json::from_str(include_str!(
        "../../../outputs/sfx-batch71/chip-retro-menu-select-root-anchor-v1/human-response.json"
    ))
    .expect("strictly decoded saved human rejection");
    pack.validate_human_review(&response)
        .expect("human rejection remains bound to exact root pack");
    assert!(!response.event_clarity);
    assert!(response.causal_coherence);
    assert!(!response.theme_identity_clear);
    assert!(!response.comfort);
    assert!(!response.repetition_suitable);
    assert!(!response.production_usable);
    assert_eq!(
        response.quality_tier,
        SystemInteractionCandidateQualityTier::Reject
    );
    assert_eq!(
        response.decision_confidence,
        SystemInteractionCandidateDecisionConfidence::High
    );
    assert_eq!(response.notes, "质量非常差的一声电子音，");
    assert!(!response.production_qualification_granted);
}

#[test]
fn batch71_human_rejection_is_the_tenth_regression_without_calibration_authority() {
    let registry = SystemInteractionGateDatasetRegistryV1::parse_json(include_str!(
        "../../../schemas/sfx/qualification/system-interaction-gate-dataset-registry.v1.json"
    ))
    .expect("strict gate registry");
    assert_eq!(registry.known_regression_set.len(), 10);
    let batch71 = registry
        .known_regression_set
        .last()
        .expect("Batch 71 regression evidence");
    assert_eq!(batch71.batch_id, "batch71");
    assert_eq!(
        batch71.evidence_sha256,
        "7656171346d0ac157f4ae05c358f655a7fcee32dc94f45b7e8730fef2ca482ba"
    );
    assert!(!batch71.used_for_threshold_fitting);
    assert!(!batch71.used_as_performance_holdout);
    assert_eq!(registry.calibration_set.a_grade_anchors.len(), 1);
    assert_eq!(
        registry.calibration_set.a_grade_anchors[0].legacy_event_id,
        "item_docked"
    );
}

#[test]
fn root_anchor_rejects_fake_comparator_and_declared_delta() {
    let mut score = score();
    score.anchor_event_id = "data_sync_completed".to_owned();
    score.declared_topology_change_dimensions =
        vec![timbre_application::SystemInteractionTopologyChangeDimension::SourceMechanism];
    let outcome = SystemInteractionCandidatePipeline::new(ChipRetroMenuSelectRootRenderer)
        .execute_root_anchor(&score)
        .expect("blocked outcome");
    assert!(!outcome.receipt().passed);
    assert!(
        outcome
            .receipt()
            .error_codes
            .contains(&"root_anchor_self_binding_required".to_owned())
    );
    assert!(
        outcome
            .receipt()
            .error_codes
            .contains(&"root_anchor_declares_comparator_change".to_owned())
    );
}
