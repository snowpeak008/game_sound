use timbre_application::{
    CleanDigitalServiceLinkCandidateRenderer, SystemInteractionActionEvidenceV1,
    SystemInteractionActionOntologyPolicyV1, SystemInteractionActionOntologyRecordV1,
    SystemInteractionCandidateDecisionConfidence, SystemInteractionCandidatePipeline,
    SystemInteractionCandidateQualityTier, SystemInteractionCatalogCandidateHumanReviewV1,
    SystemInteractionCatalogCandidateReviewPackV1, SystemInteractionCatalogReviewTargetV1,
    SystemInteractionEventScoreV1, SystemInteractionScoreDrivenRendererPort,
};

fn anchor() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
    ))
    .expect("accepted clean-digital anchor score")
}

fn candidate() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../schemas/sfx/qualification/system-interaction-event-score.clean-digital-service-link-established.v1.json"
    ))
    .expect("service-link candidate score")
}

fn policy() -> SystemInteractionActionOntologyPolicyV1 {
    SystemInteractionActionOntologyPolicyV1::parse_json(include_str!(
        "../../../schemas/sfx/qualification/system-interaction-action-ontology-policy.v1.json"
    ))
    .expect("action ontology policy")
}

fn ontology(
    policy: &SystemInteractionActionOntologyPolicyV1,
) -> SystemInteractionActionOntologyRecordV1 {
    SystemInteractionActionOntologyRecordV1::parse_json(
        include_str!(
            "../../../schemas/sfx/qualification/system-interaction-action-ontology.clean-digital-service-link-established.v1.json"
        ),
        policy,
    )
    .expect("service-link ontology")
}

fn evidence() -> Vec<SystemInteractionActionEvidenceV1> {
    [
        include_str!(
            "../../../schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.product-behavior.v1.json"
        ),
        include_str!(
            "../../../schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.scheduling-integration.v1.json"
        ),
    ]
    .into_iter()
    .map(|json| SystemInteractionActionEvidenceV1::parse_json(json).expect("action evidence"))
    .collect()
}

#[test]
fn service_link_requires_exact_ontology_context_and_is_byte_stable() {
    let anchor = anchor();
    let candidate = candidate();
    let policy = policy();
    let ontology = ontology(&policy);
    let evidence = evidence();

    let bypass = SystemInteractionCandidatePipeline::new(CleanDigitalServiceLinkCandidateRenderer)
        .execute(&anchor, &candidate)
        .expect("ontology-less pipeline outcome");
    assert!(!bypass.receipt().passed);
    assert_eq!(
        bypass.receipt().error_codes,
        ["action_ontology_context_required"]
    );

    let first = SystemInteractionCandidatePipeline::new(CleanDigitalServiceLinkCandidateRenderer)
        .execute_with_action_ontology(&anchor, &candidate, &ontology, &policy, &evidence)
        .expect("first ontology-bound pipeline");
    let second = SystemInteractionCandidatePipeline::new(CleanDigitalServiceLinkCandidateRenderer)
        .execute_with_action_ontology(&anchor, &candidate, &ontology, &policy, &evidence)
        .expect("second ontology-bound pipeline");

    assert!(first.receipt().passed, "{:?}", first.receipt());
    assert!(first.receipt().review_pack_allowed);
    assert!(first.receipt().causal_phase_legibility_passed);
    assert!(first.receipt().causal_radiation_passed);
    assert!(first.receipt().detected_onset_times_ms.len() <= 1);
    assert_eq!(
        first.receipt().engine_source_sha256.as_deref(),
        Some(CleanDigitalServiceLinkCandidateRenderer::source_sha256().as_str())
    );
    assert_eq!(
        first.receipt().candidate_wav_sha256,
        second.receipt().candidate_wav_sha256
    );
    assert_eq!(
        first
            .into_review_candidate()
            .expect("first review candidate")
            .wav_bytes(),
        second
            .into_review_candidate()
            .expect("second review candidate")
            .wav_bytes()
    );
}

#[test]
fn service_link_renderer_rejects_a_relabelled_parent_phase() {
    let mut drifted = candidate();
    drifted.phases[0].phase_id = "data_register".to_owned();
    drifted.phases[0].material_motion = "brief_registration".to_owned();
    assert!(
        CleanDigitalServiceLinkCandidateRenderer
            .render_score(&drifted)
            .is_err()
    );
}

#[test]
fn service_link_catalog_review_target_closes_to_connect_without_legacy_confirm_alias() {
    let anchor = anchor();
    let candidate = candidate();
    let policy = policy();
    let ontology = ontology(&policy);
    let evidence = evidence();
    let outcome = SystemInteractionCandidatePipeline::new(CleanDigitalServiceLinkCandidateRenderer)
        .execute_with_action_ontology(&anchor, &candidate, &ontology, &policy, &evidence)
        .expect("ontology-bound pipeline");
    let target = SystemInteractionCatalogReviewTargetV1::registered(
        "clean_digital_service_link_established_to_connect_v1",
        "crystal_tech--balanced",
    )
    .expect("registered catalog target");
    assert_eq!(target.slot_id, "connect");
    assert_eq!(target.candidate_event_id, "service_link_established");
    let pack = SystemInteractionCatalogCandidateReviewPackV1::build(
        target,
        outcome
            .into_review_candidate()
            .expect("machine-approved candidate"),
    )
    .expect("catalog review pack");
    assert_eq!(pack.manifest().items.len(), 1);
    assert!(!pack.manifest().production_reachable);
    let item = &pack.manifest().items[0];
    assert!(
        !pack
            .read_audio(&pack.manifest().package_sha256, &item.slot_id)
            .expect("catalog-bound audio")
            .is_empty()
    );

    let submission = SystemInteractionCatalogCandidateHumanReviewV1 {
        contract: "timbre_system_interaction_catalog_candidate_human_review_v1".to_owned(),
        review_id: "review_01".to_owned(),
        reviewer_id: "human_reviewer".to_owned(),
        reviewed_at_utc: "2026-08-23T00:00:00Z".to_owned(),
        package_id: pack.manifest().package_id.clone(),
        package_sha256: pack.manifest().package_sha256.clone(),
        slot_id: item.slot_id.clone(),
        candidate_score_sha256: item.candidate_score_sha256.clone(),
        candidate_wav_sha256: item.candidate_wav_sha256.clone(),
        preflight_receipt_sha256: item.preflight_receipt_sha256.clone(),
        catalog_target: pack.manifest().catalog_target.clone(),
        event_clarity: false,
        causal_coherence: true,
        comfort: true,
        repetition_suitable: true,
        production_usable: false,
        theme_cohesive: true,
        quality_tier: SystemInteractionCandidateQualityTier::Marginal,
        decision_confidence: SystemInteractionCandidateDecisionConfidence::High,
        notes: "听感仍需人耳决定，合同只证明绑定。".to_owned(),
        human_review_complete: true,
        production_qualification_granted: false,
    };
    pack.validate_human_review(&submission)
        .expect("negative or marginal human evidence remains valid evidence");
    let mut rebound = submission;
    rebound.catalog_target.slot_id = "confirm_light".to_owned();
    assert!(pack.validate_human_review(&rebound).is_err());
}
