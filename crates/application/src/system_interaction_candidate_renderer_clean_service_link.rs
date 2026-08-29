use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScoreV1, SystemInteractionPhaseEntryBehavior,
    SystemInteractionPhaseTopology, SystemInteractionScoreDrivenRenderV1,
    SystemInteractionScoreDrivenRendererPort, SystemInteractionScoreSourceKind,
    SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const TOTAL_DURATION_MS: u32 = 400;
const ACTIVE_START_MS: u32 = 26;
const ACTIVE_DURATION_MS: u32 = 300;

/// A one-action clean-digital link gesture. Two simultaneous endpoint spectra become mutually
/// coupled inside one continuous excitation; there is no register/settle pair or second onset.
#[derive(Debug, Clone, Copy, Default)]
pub struct CleanDigitalServiceLinkCandidateRenderer;

impl CleanDigitalServiceLinkCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_clean_service_link.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_service_link_established"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for CleanDigitalServiceLinkCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let phase = score.phases.first();
        if score.theme_id != "clean_digital"
            || score.event_id != "service_link_established"
            || score.anchor_event_id != "data_sync_completed"
            || score.engine_render_function != "render_service_link_established"
            || score.phase_topology != SystemInteractionPhaseTopology::SingleContinuousAction
            || score.phases.len() != 1
            || !score.transitions.is_empty()
            || phase.is_none_or(|phase| {
                phase.phase_id != "endpoint_coupling"
                    || phase.causal_role != "couple"
                    || phase.source_kind != SystemInteractionScoreSourceKind::FmOperatorGraph
                    || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
                    || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
                    || phase.material_motion != "dual_endpoint_coupling"
                    || phase.state_model_id.as_deref() != Some("service_link_coupling_state")
                    || phase.start_ms != ACTIVE_START_MS
                    || phase.duration_ms != ACTIVE_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_service_link_coupling_state"]
            })
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "candidate score is not supported by the clean-digital service-link registry",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("candidate duration overflow")
        })?;
        let mut left = vec![0.0_f64; frame_count];
        let mut right = vec![0.0_f64; frame_count];
        render_service_link_coupling(&mut left, -0.0035, -0.012);
        render_service_link_coupling(&mut right, 0.0035, 0.012);
        condition_active_region(&mut left, 0.29);
        condition_active_region(&mut right, 0.29);

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_clean_service_link.rs"
            )
            .to_vec(),
            phase_audits: vec![SystemInteractionEnginePhaseAuditV1 {
                phase_id: "endpoint_coupling".to_owned(),
                render_functions: vec!["_service_link_coupling_state".to_owned()],
                observed_noise_weight_milli: 0,
            }],
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

fn render_service_link_coupling(samples: &mut [f64], detune: f64, phase_bias: f64) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded start");
    let active_frames =
        usize::try_from(ACTIVE_DURATION_MS.saturating_mul(48)).expect("bounded duration");
    let end = start.saturating_add(active_frames).min(samples.len());
    let duration = (end - start).max(1) as f64 / f64::from(SAMPLE_RATE_HZ);
    let local_hz = 586.0 * (1.0 + detune);
    let remote_hz = 913.0 * (1.0 - detune * 0.7);
    let mut local_phase = phase_bias;
    let mut remote_phase = 0.41 - phase_bias;
    let mut coupling_phase = -0.23 + phase_bias;
    let mut continuity_phase = 0.19 + phase_bias;

    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = (age / duration).clamp(0.0, 1.0);
        let coupling = smoothstep(((progress - 0.08) / 0.56).clamp(0.0, 1.0));
        let attack = smoothstep((age / 0.009).clamp(0.0, 1.0));
        let release = if progress < 0.64 {
            1.0
        } else {
            smoothstep(((1.0 - progress) / 0.36).clamp(0.0, 1.0))
        };

        local_phase += TAU * local_hz / f64::from(SAMPLE_RATE_HZ);
        remote_phase += TAU * remote_hz / f64::from(SAMPLE_RATE_HZ);
        coupling_phase += TAU * 331.0 / f64::from(SAMPLE_RATE_HZ);
        continuity_phase += TAU * 719.0 / f64::from(SAMPLE_RATE_HZ);

        let local_index = 0.18 - 0.07 * coupling;
        let remote_index = 0.15 - 0.05 * coupling;
        let local = (local_phase + local_index * coupling_phase.sin()).sin();
        let remote = (remote_phase + remote_index * (coupling_phase + 0.73).sin()).sin();
        let joined =
            (0.58 * local + 0.42 * remote) * (0.82 + 0.18 * (coupling_phase * 0.5).sin().abs());
        let uncoupled = 0.72 * local + 0.23 * remote;
        let gesture = uncoupled * (1.0 - coupling) + joined * coupling;
        // A quiet, fixed continuity mode prevents the endpoint interference pattern from falling
        // silent and being heard as a second trigger. It is part of the same coupling state, not
        // a decorative re-excitation.
        let body = 0.68 * gesture + 0.32 * continuity_phase.sin();
        *sample = attack * release * body;
    }
}

fn smoothstep(value: f64) -> f64 {
    value * value * (3.0 - 2.0 * value)
}

fn condition_active_region(samples: &mut [f64], target_peak: f64) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded active start");
    let active_frames =
        usize::try_from(ACTIVE_DURATION_MS.saturating_mul(48)).expect("bounded duration");
    let end = start.saturating_add(active_frames).min(samples.len());
    let active = &mut samples[start..end];
    let mean = active.iter().sum::<f64>() / active.len().max(1) as f64;
    for sample in active.iter_mut() {
        *sample -= mean;
    }
    let peak = active
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0_f64, f64::max);
    if peak > 0.0 {
        let gain = target_peak / peak;
        for sample in active.iter_mut() {
            *sample *= gain;
        }
    }
    let fade = 192.min(active.len() / 2);
    for index in 0..fade {
        let gain = index as f64 / fade.max(1) as f64;
        active[index] *= gain;
        let tail = active.len() - 1 - index;
        active[tail] *= gain;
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
