use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnergyRelation,
    SystemInteractionEnginePhaseAuditV1, SystemInteractionEventScoreV1,
    SystemInteractionPhaseEntryBehavior, SystemInteractionPhaseTopology,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const TOTAL_DURATION_MS: u32 = 500;
const ACTIVE_START_MS: u32 = 35;
const ACTIVE_END_MS: u32 = 435;

/// A clean-digital credential signal whose inharmonic phase error continuously converges into one
/// centered authorization lock. It deliberately has one oscillator state and no second onset.
#[derive(Debug, Clone, Copy, Default)]
pub struct CleanDigitalCredentialLockCandidateRenderer;

impl CleanDigitalCredentialLockCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_clean_credential.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_credential_phase_lock"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for CleanDigitalCredentialLockCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        if score.theme_id != "clean_digital"
            || score.event_id != "credential_verified"
            || score.anchor_event_id != "data_sync_completed"
            || score.engine_render_function != "render_credential_phase_lock"
            || score.phase_topology != SystemInteractionPhaseTopology::ContinuousStateTransition
            || score.phases.len() != 2
            || score.transitions.len() != 1
            || score.phases.iter().any(|phase| {
                phase.source_kind != SystemInteractionScoreSourceKind::FmOperatorGraph
                    || phase.state_model_id.as_deref() != Some("credential_phase_lock_state")
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_credential_phase_lock_state"]
            })
            || score.phases[0].phase_id != "credential_alignment"
            || score.phases[0].causal_role != "align"
            || score.phases[0].material_motion != "phase_error_converges"
            || score.phases[0].source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
            || score.phases[0].entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
            || score.phases[0].start_ms != ACTIVE_START_MS
            || score.phases[0].duration_ms != 180
            || score.phases[1].phase_id != "authorization_lock"
            || score.phases[1].causal_role != "lock"
            || score.phases[1].material_motion != "phase_coherence_stabilizes"
            || score.phases[1].source_role != SystemInteractionScoreSourceRole::Closure
            || score.phases[1].entry_behavior
                != SystemInteractionPhaseEntryBehavior::ContinuousTransfer
            || score.phases[1].start_ms != 180
            || score.phases[1].duration_ms != 255
            || score.transitions[0].from != "credential_alignment"
            || score.transitions[0].to != "authorization_lock"
            || score.transitions[0].energy_relation
                != SystemInteractionEnergyRelation::ContinuousTransfer
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "candidate score is not supported by the clean-digital credential lock registry",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("candidate duration overflow")
        })?;
        let mut left = vec![0.0_f64; frame_count];
        let mut right = vec![0.0_f64; frame_count];
        render_credential_phase_lock(&mut left, -0.000_28, -0.018);
        render_credential_phase_lock(&mut right, 0.000_28, 0.018);
        condition_active_region(
            &mut left,
            usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded active start"),
            usize::try_from(ACTIVE_END_MS.saturating_mul(48)).expect("bounded active end"),
            0.31,
        );
        condition_active_region(
            &mut right,
            usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded active start"),
            usize::try_from(ACTIVE_END_MS.saturating_mul(48)).expect("bounded active end"),
            0.31,
        );

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_clean_credential.rs"
            )
            .to_vec(),
            phase_audits: score
                .phases
                .iter()
                .map(|phase| SystemInteractionEnginePhaseAuditV1 {
                    phase_id: phase.phase_id.clone(),
                    render_functions: vec!["_credential_phase_lock_state".to_owned()],
                    observed_noise_weight_milli: 0,
                })
                .collect(),
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

fn render_credential_phase_lock(samples: &mut [f64], detune: f64, phase_bias: f64) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded start");
    let end = usize::try_from(ACTIVE_END_MS.saturating_mul(48))
        .expect("bounded end")
        .min(samples.len());
    let duration = (end - start).max(1) as f64 / f64::from(SAMPLE_RATE_HZ);
    let carrier_hz = 704.0 * (1.0 + detune);
    let mut carrier_phase = phase_bias;
    let mut modulator_a_phase = 0.17 + phase_bias;
    let mut modulator_b_phase = -0.31 + phase_bias;

    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = (age / duration).clamp(0.0, 1.0);
        let lock = smoothstep(((progress - 0.26) / 0.46).clamp(0.0, 1.0));
        let attack = (age / 0.006).min(1.0);
        let release = if progress < 0.62 {
            1.0
        } else {
            (1.0 - (progress - 0.62) / 0.38).clamp(0.0, 1.0).powf(1.35)
        };

        // The carrier stays fixed: only the phase error and sideband complexity converge. This is
        // intentionally not a rising success tone or a scanner sweep.
        let ratio_a = 1.613 + (1.5 - 1.613) * lock;
        let ratio_b = 0.731 + (0.75 - 0.731) * lock;
        let modulation_index = 0.29 * (1.0 - lock) + 0.055 * lock;
        let mismatch = 0.34 * (1.0 - lock);
        carrier_phase += TAU * carrier_hz / f64::from(SAMPLE_RATE_HZ);
        modulator_a_phase += TAU * carrier_hz * ratio_a / f64::from(SAMPLE_RATE_HZ);
        modulator_b_phase += TAU * carrier_hz * ratio_b / f64::from(SAMPLE_RATE_HZ);
        let phase_error = modulation_index * modulator_a_phase.sin()
            + 0.42 * modulation_index * (modulator_b_phase + mismatch).sin();
        let coherent_body = (carrier_phase + phase_error).sin();
        let credential_trace = (carrier_phase * 1.5 + 0.23).sin();
        let trace_weight = 0.18 * (1.0 - lock);
        let stable_weight = 0.82 + 0.18 * lock;
        *sample = attack
            * release
            * (0.20 + 0.80 * smoothstep((progress / 0.18).clamp(0.0, 1.0)))
            * (stable_weight * coherent_body + trace_weight * credential_trace);
    }
}

fn smoothstep(value: f64) -> f64 {
    value * value * (3.0 - 2.0 * value)
}

fn condition_active_region(samples: &mut [f64], start: usize, end: usize, target_peak: f64) {
    let end = end.min(samples.len());
    if start >= end {
        return;
    }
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
    let count = 192.min(active.len() / 2);
    for index in 0..count {
        let gain = index as f64 / count.max(1) as f64;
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
