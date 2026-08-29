use timbre_application::{
    DryTactileToggleRadiatingCandidateRenderer, SystemInteractionCandidatePipeline,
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
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-toggle-radiating-candidate.v1.json"
    ))
    .expect("radiating dry-tactile candidate score")
}

fn radiation_metrics(wav: &[u8]) -> (u16, u32) {
    let samples = wav[44..]
        .chunks_exact(6)
        .map(|frame| {
            fn i24(bytes: &[u8]) -> f64 {
                let raw =
                    i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
                f64::from(if raw & 0x80_0000 == 0 {
                    raw
                } else {
                    raw - 0x100_0000
                }) / 8_388_608.0
            }
            (i24(&frame[..3]) + i24(&frame[3..])) * 0.5
        })
        .collect::<Vec<_>>();
    let total_energy = samples.iter().map(|sample| sample * sample).sum::<f64>();
    let rc = 1.0 / (std::f64::consts::TAU * 300.0);
    let alpha = rc / (rc + 1.0 / 48_000.0);
    let mut previous_input = 0.0_f64;
    let mut previous_output = 0.0_f64;
    let mut highpass_energy = 0.0_f64;
    let mut peak = 0.0_f64;
    for sample in &samples {
        let output = alpha * (previous_output + *sample - previous_input);
        previous_input = *sample;
        previous_output = output;
        highpass_energy += output * output;
        peak = peak.max(sample.abs());
    }
    let highpass_share = (highpass_energy / total_energy * 1_000.0).round() as u16;
    let rms = (total_energy / samples.len() as f64).sqrt();
    let crest = (20.0 * (peak / rms).log10() * 1_000.0).round() as u32;
    (highpass_share, crest)
}

#[test]
fn surface_velocity_renderer_passes_phase_and_radiation_gates_offline() {
    let outcome =
        SystemInteractionCandidatePipeline::new(DryTactileToggleRadiatingCandidateRenderer)
            .execute(&anchor(), &candidate())
            .expect("candidate pipeline");
    assert!(outcome.receipt().passed, "{:?}", outcome.receipt());
    assert!(outcome.receipt().review_pack_allowed);
    assert!(outcome.receipt().causal_phase_legibility_passed);
    assert!(outcome.receipt().causal_radiation_passed);
    assert!(outcome.receipt().error_codes.is_empty());
    assert_eq!(
        outcome.receipt().engine_source_sha256.as_deref(),
        Some(DryTactileToggleRadiatingCandidateRenderer::source_sha256().as_str())
    );
    assert_eq!(
        outcome.receipt().candidate_wav_sha256.as_deref(),
        Some("c29be386fa4d7e37c8b433a35b5c03b3268714f16e19b8d15ff22b2ba323e0d8")
    );
    let approved = outcome
        .into_review_candidate()
        .expect("machine-approved audio");
    let metrics = radiation_metrics(approved.wav_bytes());
    assert_eq!(metrics, (517, 16_428));
}

#[test]
fn radiating_renderer_rejects_displacement_model_score_identity() {
    let mut drifted = candidate();
    drifted.phases[0].render_functions = vec!["_over_center_switch_state".to_owned()];
    assert!(
        DryTactileToggleRadiatingCandidateRenderer
            .render_score(&drifted)
            .is_err()
    );
}
