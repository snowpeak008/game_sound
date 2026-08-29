use std::f64::consts::{PI, TAU};

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScoreV1, SystemInteractionPhaseEntryBehavior,
    SystemInteractionPhaseTopology, SystemInteractionScoreDrivenRenderV1,
    SystemInteractionScoreDrivenRendererPort, SystemInteractionScoreSourceKind,
    SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const TOTAL_DURATION_MS: u32 = 140;
const ACTIVE_START_MS: u32 = 8;
const ACTIVE_DURATION_MS: u32 = 104;

/// A new-theme root anchor for a chip-constrained selection event.
///
/// The engine models one 8-bit pulse-channel cell being claimed: the duty cycle and pitch move
/// once into a stable quantized state, then the same excitation ends. There is no second onset,
/// acknowledgement tail, borrowed anchor score, noise layer, or decorative closure.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChipRetroMenuSelectRootRenderer;

impl ChipRetroMenuSelectRootRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_chip_retro_select.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_chip_retro_menu_item_selected"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for ChipRetroMenuSelectRootRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let phase = score.phases.first();
        if score.theme_id != "chip_retro"
            || score.event_id != "menu_item_selected"
            || score.anchor_event_id != score.event_id
            || score.engine_render_function != "render_chip_retro_menu_item_selected"
            || score.phase_topology != SystemInteractionPhaseTopology::SingleContinuousAction
            || score.phases.len() != 1
            || !score.transitions.is_empty()
            || !score.declared_topology_change_dimensions.is_empty()
            || score.frozen_noise_seed.is_some()
            || phase.is_none_or(|phase| {
                phase.phase_id != "selection_cell_claim"
                    || phase.causal_role != "claim"
                    || phase.source_kind != SystemInteractionScoreSourceKind::BandLimitedHarmonic
                    || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
                    || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
                    || phase.material_motion != "quantized_pulse_cell_lock"
                    || phase.state_model_id.as_deref() != Some("chip_cursor_selection_state")
                    || phase.start_ms != ACTIVE_START_MS
                    || phase.duration_ms != ACTIVE_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_render_quantized_selection_claim"]
            })
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "score is not the registered chip-retro root selection event",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("root anchor duration overflow")
        })?;
        let mut samples = vec![0.0_f64; frame_count];
        render_quantized_selection_claim(&mut samples);
        condition_active_region(&mut samples, 0.255);

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_chip_retro_select.rs"
            )
            .to_vec(),
            phase_audits: vec![SystemInteractionEnginePhaseAuditV1 {
                phase_id: "selection_cell_claim".to_owned(),
                render_functions: vec!["_render_quantized_selection_claim".to_owned()],
                observed_noise_weight_milli: 0,
            }],
            wav_bytes: encode_pcm24_stereo(&samples),
        })
    }
}

fn render_quantized_selection_claim(samples: &mut [f64]) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded start");
    let active_frames =
        usize::try_from(ACTIVE_DURATION_MS.saturating_mul(48)).expect("bounded duration");
    let end = start.saturating_add(active_frames).min(samples.len());
    let duration = (end - start).max(1) as f64 / f64::from(SAMPLE_RATE_HZ);
    let mut phase = 0.0_f64;

    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = (age / duration).clamp(0.0, 1.0);
        // One state claim: a short travel into the selected cell, followed by a stable body.
        // The frequency and duty cycle stop moving together; no later event is introduced.
        let claim = smoothstep((progress / 0.32).clamp(0.0, 1.0));
        let frequency_hz = 548.0 + 122.0 * claim;
        let duty = 0.27 + 0.12 * claim;
        phase = (phase + TAU * frequency_hz / f64::from(SAMPLE_RATE_HZ)) % TAU;

        let mut pulse = 0.0_f64;
        for harmonic in 1..=5 {
            let n = f64::from(harmonic);
            let coefficient = 2.0 * (PI * n * duty).sin() / (PI * n);
            pulse += coefficient * (n * phase - PI * n * duty).sin();
        }
        let sub = 0.12 * (phase * 0.5).sin();
        let attack = smoothstep((age / 0.0035).clamp(0.0, 1.0));
        let release = if progress < 0.58 {
            1.0
        } else {
            smoothstep(((1.0 - progress) / 0.42).clamp(0.0, 1.0))
        };
        // A 4-bit gain contour is the theme mechanism, not a post-render style preset.
        let envelope = quantize_4bit(attack * release * (1.0 - 0.18 * claim));
        *sample = envelope * (0.76 * pulse + sub);
    }
}

fn quantize_4bit(value: f64) -> f64 {
    (value.clamp(0.0, 1.0) * 15.0).round() / 15.0
}

fn smoothstep(value: f64) -> f64 {
    value * value * (3.0 - 2.0 * value)
}

fn condition_active_region(samples: &mut [f64], target_peak: f64) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded start");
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
    let fade = 72.min(active.len() / 2);
    for index in 0..fade {
        let gain = index as f64 / fade.max(1) as f64;
        active[index] *= gain;
        let tail = active.len() - 1 - index;
        active[tail] *= gain;
    }
}

fn encode_pcm24_stereo(samples: &[f64]) -> Vec<u8> {
    let data_size = u32::try_from(samples.len().saturating_mul(6)).unwrap_or(u32::MAX);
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
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
        bytes.extend_from_slice(&value.to_le_bytes()[..3]);
        bytes.extend_from_slice(&value.to_le_bytes()[..3]);
    }
    bytes
}
