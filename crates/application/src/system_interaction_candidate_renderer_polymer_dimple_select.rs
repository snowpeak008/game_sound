use std::f64::consts::{PI, TAU};

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScoreV1, SystemInteractionPhaseEntryBehavior,
    SystemInteractionPhaseTopology, SystemInteractionScoreDrivenRenderV1,
    SystemInteractionScoreDrivenRendererPort, SystemInteractionScoreSourceKind,
    SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const OVERSAMPLE: usize = 4;
const TOTAL_DURATION_MS: u32 = 80;
const ACTIVE_START_MS: u32 = 2;
const ACTIVE_DURATION_MS: u32 = 64;
const TARGET_PEAK: f64 = 0.27;

/// Root renderer for a soft, non-final menu-selection gesture.
///
/// The source is a bistable polymer membrane. A single bounded force moves the membrane across
/// its energy barrier; the same state then damps into its seated position. Audible radiation is
/// derived from the membrane velocity and its two coupled flexural modes. There is no oscillator
/// carrier, noise layer, borrowed audio, or separately mixed closure hit.
#[derive(Debug, Clone, Copy, Default)]
pub struct PolymerDimpleMenuSelectRootRenderer;

impl PolymerDimpleMenuSelectRootRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_polymer_dimple_select.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_polymer_dimple_menu_item_selected"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for PolymerDimpleMenuSelectRootRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let phase = score.phases.first();
        if score.theme_id != "polymer_dimple"
            || score.event_id != "menu_item_selected"
            || score.anchor_event_id != score.event_id
            || score.engine_render_function != "render_polymer_dimple_menu_item_selected"
            || score.phase_topology != SystemInteractionPhaseTopology::SingleContinuousAction
            || score.phases.len() != 1
            || !score.transitions.is_empty()
            || !score.declared_topology_change_dimensions.is_empty()
            || score.frozen_noise_seed.is_some()
            || phase.is_none_or(|phase| {
                phase.phase_id != "membrane_dimple_seat"
                    || phase.causal_role != "seat"
                    || phase.source_kind != SystemInteractionScoreSourceKind::MassSpringState
                    || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
                    || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
                    || phase.material_motion != "bistable_membrane_crosses_and_settles"
                    || phase.state_model_id.as_deref() != Some("polymer_selection_membrane_state")
                    || phase.start_ms != ACTIVE_START_MS
                    || phase.duration_ms != ACTIVE_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_integrate_bistable_membrane_seat"]
            })
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "score is not the frozen polymer-dimple root selection event",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("polymer-dimple duration overflow")
        })?;
        let mut samples = vec![0.0_f64; frame_count];
        integrate_bistable_membrane_seat(&mut samples);
        condition_active_region(&mut samples, TARGET_PEAK);

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_polymer_dimple_select.rs"
            )
            .to_vec(),
            phase_audits: vec![SystemInteractionEnginePhaseAuditV1 {
                phase_id: "membrane_dimple_seat".to_owned(),
                render_functions: vec!["_integrate_bistable_membrane_seat".to_owned()],
                observed_noise_weight_milli: 0,
            }],
            wav_bytes: encode_pcm24_stereo(&samples),
        })
    }
}

fn integrate_bistable_membrane_seat(samples: &mut [f64]) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded start");
    let active_frames =
        usize::try_from(ACTIVE_DURATION_MS.saturating_mul(48)).expect("bounded duration");
    let end = start.saturating_add(active_frames).min(samples.len());
    let sub_rate = f64::from(SAMPLE_RATE_HZ) * OVERSAMPLE as f64;
    let time_step = 1.0 / sub_rate;

    // The membrane coordinate starts in one stable well. One short force crosses the central
    // barrier, after which no external action remains and the same state settles in the new well.
    let membrane_omega = TAU * 86.0;
    let mut membrane_position = -1.0_f64;
    let mut membrane_velocity = 0.0_f64;
    let mut previous_acceleration = 0.0_f64;
    let mut velocity_lowpass = 0.0_f64;

    // Coupled flexural modes radiate the otherwise mostly sub-audible membrane travel. Their
    // short damping is part of the polymer model and prevents a pitched or ringing tail.
    let mode_omegas = [TAU * 735.0, TAU * 1_365.0];
    let mode_damping = [0.105_f64, 0.145_f64];
    let mode_coupling = [0.78_f64, -0.31_f64];
    let mut mode_position = [0.0_f64; 2];
    let mut mode_velocity = [0.0_f64; 2];

    for (frame_offset, sample) in samples[start..end].iter_mut().enumerate() {
        let mut accumulated = 0.0_f64;
        for substep in 0..OVERSAMPLE {
            let sub_index = frame_offset.saturating_mul(OVERSAMPLE) + substep;
            let age = sub_index as f64 / sub_rate;
            let force = if age < 0.0085 {
                let phase = PI * age / 0.0085;
                180_000.0 * phase.sin().powi(2)
            } else {
                0.0
            };
            let restoring =
                membrane_omega.powi(2) * (membrane_position.powi(3) - membrane_position);
            let acceleration = force - 0.31 * membrane_omega * membrane_velocity - restoring;
            let previous_position = membrane_position;
            membrane_velocity += acceleration * time_step;
            membrane_position += membrane_velocity * time_step;
            membrane_position = membrane_position.clamp(-1.35, 1.35);
            membrane_velocity = membrane_velocity.clamp(-620.0, 620.0);

            // A membrane radiates velocity changes rather than its static displacement. The
            // 300-Hz state high-pass is implemented as a radiation observation, not as styling.
            let highpass_alpha = 1.0 - (-TAU * 310.0 * time_step).exp();
            velocity_lowpass += highpass_alpha * (membrane_velocity - velocity_lowpass);
            let surface_velocity = membrane_velocity - velocity_lowpass;
            let jerk = (acceleration - previous_acceleration) * time_step;
            previous_acceleration = acceleration;
            let modal_drive = 2.4 * surface_velocity + 0.18 * jerk;

            for mode in 0..mode_omegas.len() {
                let omega = mode_omegas[mode];
                let mode_acceleration = mode_coupling[mode] * modal_drive
                    - 2.0 * mode_damping[mode] * omega * mode_velocity[mode]
                    - omega.powi(2) * mode_position[mode];
                mode_velocity[mode] += mode_acceleration * time_step;
                mode_position[mode] += mode_velocity[mode] * time_step;
            }
            if previous_position < 0.0 && membrane_position >= 0.0 {
                // Crossing the physical barrier transfers a bounded part of the existing shell
                // momentum into flexural motion. This is not a second impact or re-excitation.
                mode_velocity[0] += 0.000_5 * membrane_velocity;
                mode_velocity[1] -= 0.000_2 * membrane_velocity;
            }

            accumulated +=
                0.74 * mode_velocity[0] + 0.26 * mode_velocity[1] + 0.000_4 * surface_velocity;
        }
        *sample = accumulated / OVERSAMPLE as f64;
    }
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
    if peak > 0.0 && peak.is_finite() {
        let gain = target_peak / peak;
        for sample in active.iter_mut() {
            *sample *= gain;
        }
    }
    apply_boundary_fades(active, 72, 192);
}

fn apply_boundary_fades(samples: &mut [f64], fade_in_frames: usize, fade_out_frames: usize) {
    let fade_in = fade_in_frames.min(samples.len() / 2);
    for index in 0..fade_in {
        samples[index] *= index as f64 / fade_in.max(1) as f64;
    }
    let fade_out = fade_out_frames.min(samples.len() / 2);
    for index in 0..fade_out {
        let tail = samples.len() - 1 - index;
        samples[tail] *= index as f64 / fade_out.max(1) as f64;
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
