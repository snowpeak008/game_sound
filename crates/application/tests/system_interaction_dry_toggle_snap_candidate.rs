use timbre_application::{
    DryTactileToggleSnapCandidateRenderer, SystemInteractionCandidatePipeline,
    SystemInteractionEventScoreV1, SystemInteractionScoreDrivenRendererPort,
};

fn anchor() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-anchor.v1.json"
    ))
    .expect("accepted dry-tactile anchor score")
}

fn candidate() -> SystemInteractionEventScoreV1 {
    SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-toggle-snap-candidate.v1.json"
    ))
    .expect("dry-tactile bistable toggle candidate score")
}

#[test]
fn human_rejected_single_snap_is_now_machine_blocked() {
    let outcome = SystemInteractionCandidatePipeline::new(DryTactileToggleSnapCandidateRenderer)
        .execute(&anchor(), &candidate())
        .expect("candidate pipeline");
    assert!(!outcome.receipt().passed, "{:?}", outcome.receipt());
    assert!(!outcome.receipt().review_pack_allowed);
    assert!(!outcome.receipt().causal_phase_legibility_passed);
    assert!(
        outcome
            .receipt()
            .error_codes
            .contains(&"causal_phase_energy_share_below_contract".to_owned())
    );
    assert!(
        outcome
            .receipt()
            .error_codes
            .contains(&"causal_transition_contrast_outside_contract".to_owned())
    );
    assert_eq!(outcome.receipt().detected_onset_times_ms.len(), 1);
    assert_eq!(
        outcome.receipt().engine_source_sha256.as_deref(),
        Some(DryTactileToggleSnapCandidateRenderer::source_sha256().as_str())
    );
    assert!(outcome.into_review_candidate().is_err());
}

#[test]
fn bistable_renderer_rejects_score_identity_drift() {
    let mut drifted = candidate();
    drifted.phases[1].state_model_id = Some("unrelated_detent".to_owned());
    assert!(
        DryTactileToggleSnapCandidateRenderer
            .render_score(&drifted)
            .is_err()
    );
}
