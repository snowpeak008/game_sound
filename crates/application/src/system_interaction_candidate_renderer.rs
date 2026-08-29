use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScoreV1, SystemInteractionPhaseEntryBehavior,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Clone, Copy, Default)]
pub struct VerifiedSystemInteractionCandidateRenderer;

impl VerifiedSystemInteractionCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_verified_state_lock"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for VerifiedSystemInteractionCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let phase = score.phases.first().ok_or_else(|| {
            SystemInteractionCandidatePipelineError::new("candidate renderer requires one phase")
        })?;
        if score.theme_id != "clean_digital"
            || score.event_id != "verified_state_lock"
            || score.engine_render_function != "render_verified_state_lock"
            || score.phases.len() != 1
            || phase.source_kind != SystemInteractionScoreSourceKind::MassSpringState
            || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
            || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
            || phase.state_model_id.as_deref() != Some("digital_lock_state")
            || phase.noise_weight_milli != 0
            || phase.render_functions != ["_state_body"]
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "candidate score is not supported by the verified renderer registry",
            ));
        }
        let frame_count = usize::try_from(
            phase
                .start_ms
                .saturating_add(phase.duration_ms)
                .saturating_mul(48),
        )
        .map_err(|_| SystemInteractionCandidatePipelineError::new("candidate duration overflow"))?;
        let mut left = vec![0.0_f64; frame_count];
        let mut right = vec![0.0_f64; frame_count];
        render_state_body(&mut left, phase.start_ms, phase.duration_ms, -0.0004);
        render_state_body(&mut right, phase.start_ms, phase.duration_ms, 0.0004);
        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!("system_interaction_candidate_renderer.rs")
                .to_vec(),
            phase_audits: vec![SystemInteractionEnginePhaseAuditV1 {
                phase_id: phase.phase_id.clone(),
                render_functions: vec!["_state_body".to_owned()],
                observed_noise_weight_milli: 0,
            }],
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

fn render_state_body(channel: &mut [f64], start_ms: u32, duration_ms: u32, detune: f64) {
    let start = usize::try_from(start_ms.saturating_mul(48)).unwrap_or(usize::MAX);
    let duration_frames = usize::try_from(duration_ms.saturating_mul(48)).unwrap_or(0);
    let end = start.saturating_add(duration_frames).min(channel.len());
    let carrier_hz = 612.0 * (1.0 + detune);
    for (offset, sample) in channel[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = offset as f64 / duration_frames.max(1) as f64;
        let attack = (age / 0.004).min(1.0);
        let state_travel = (1.0 - progress).powf(1.15);
        let spring_ratio = 1.0 + 0.065 * (1.0 - progress).powi(2);
        let body = (TAU * carrier_hz * spring_ratio * age).sin();
        let latch = 0.18 * (TAU * carrier_hz * 0.5 * age + 0.12).sin();
        *sample = 0.19 * attack * state_travel * (body + latch);
    }
}

fn encode_pcm24_stereo(left: &[f64], right: &[f64]) -> Vec<u8> {
    let data_size = u32::try_from(left.len().saturating_mul(6)).unwrap_or(u32::MAX);
    let mut bytes = Vec::with_capacity(44 + usize::try_from(data_size).unwrap_or(0));
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36_u32 + data_size).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    bytes.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    bytes.extend_from_slice(&(SAMPLE_RATE_HZ * 6).to_le_bytes());
    bytes.extend_from_slice(&6_u16.to_le_bytes());
    bytes.extend_from_slice(&24_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_size.to_le_bytes());
    for (left, right) in left.iter().zip(right) {
        for sample in [left, right] {
            let value = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            bytes.extend_from_slice(&value.to_le_bytes()[..3]);
        }
    }
    bytes
}
