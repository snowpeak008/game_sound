use timbre_application::{
    CleanDigitalCredentialLockCandidateRenderer, SystemInteractionCandidatePipeline,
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
        "../../../tests/fixtures/sfx/system-interaction-event-score.clean-credential-lock-candidate.v1.json"
    ))
    .expect("clean-digital credential candidate score")
}

#[test]
fn credential_phase_lock_is_machine_approved_and_byte_stable() {
    let first =
        SystemInteractionCandidatePipeline::new(CleanDigitalCredentialLockCandidateRenderer)
            .execute(&anchor(), &candidate())
            .expect("first credential candidate pipeline");
    let second =
        SystemInteractionCandidatePipeline::new(CleanDigitalCredentialLockCandidateRenderer)
            .execute(&anchor(), &candidate())
            .expect("second credential candidate pipeline");

    assert!(first.receipt().passed, "{:?}", first.receipt());
    assert!(first.receipt().review_pack_allowed);
    assert!(first.receipt().causal_phase_legibility_passed);
    assert!(first.receipt().causal_radiation_passed);
    assert!(first.receipt().error_codes.is_empty());
    assert!(
        first.receipt().detected_onset_times_ms.len() <= 1,
        "continuous lock must not reproduce the anchor's two independent onsets: {:?}",
        first.receipt().detected_onset_times_ms
    );
    assert_eq!(
        first.receipt().engine_source_sha256.as_deref(),
        Some(CleanDigitalCredentialLockCandidateRenderer::source_sha256().as_str())
    );
    assert_eq!(
        first.receipt().candidate_wav_sha256,
        second.receipt().candidate_wav_sha256
    );
    assert_eq!(
        first
            .into_review_candidate()
            .expect("first machine-approved candidate")
            .wav_bytes(),
        second
            .into_review_candidate()
            .expect("second machine-approved candidate")
            .wav_bytes()
    );
}

#[test]
fn credential_renderer_rejects_a_relabelled_two_note_score() {
    let mut drifted = candidate();
    drifted.phase_topology =
        timbre_application::SystemInteractionPhaseTopology::SeparatedMarkThenSettle;
    drifted.transitions[0].energy_relation =
        timbre_application::SystemInteractionEnergyRelation::IndependentReexcitation;
    drifted.phases[1].entry_behavior =
        timbre_application::SystemInteractionPhaseEntryBehavior::Onset;
    assert!(
        CleanDigitalCredentialLockCandidateRenderer
            .render_score(&drifted)
            .is_err()
    );
}
