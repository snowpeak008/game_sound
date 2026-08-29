use timbre_application::{
    DryTactileToggleOverCenterCandidateRenderer, SystemInteractionCandidatePipeline,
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
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-toggle-over-center-candidate.v1.json"
    ))
    .expect("dry-tactile over-center candidate score")
}

#[test]
fn over_center_switch_is_permanently_blocked_by_the_human_discovered_radiation_gate() {
    let outcome =
        SystemInteractionCandidatePipeline::new(DryTactileToggleOverCenterCandidateRenderer)
            .execute(&anchor(), &candidate())
            .expect("candidate pipeline");
    assert!(!outcome.receipt().passed, "{:?}", outcome.receipt());
    assert!(!outcome.receipt().review_pack_allowed);
    assert!(outcome.receipt().causal_phase_legibility_passed);
    assert!(!outcome.receipt().causal_radiation_passed);
    assert_eq!(
        outcome.receipt().error_codes,
        [
            "causal_radiation_crest_below_contract",
            "causal_radiation_highpass_energy_below_contract"
        ]
    );
    assert_eq!(outcome.receipt().detected_onset_times_ms, [40, 85, 190]);
    assert_eq!(
        outcome.receipt().engine_source_sha256.as_deref(),
        Some(DryTactileToggleOverCenterCandidateRenderer::source_sha256().as_str())
    );
    assert!(outcome.into_review_candidate().is_err());
}

#[test]
fn over_center_renderer_rejects_score_identity_drift() {
    let mut drifted = candidate();
    drifted.phases[1].material_motion = "independent_closure_hit".to_owned();
    assert!(
        DryTactileToggleOverCenterCandidateRenderer
            .render_score(&drifted)
            .is_err()
    );
}
