use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScorePhaseV1, SystemInteractionEventScoreV1,
    SystemInteractionPhaseEntryBehavior, SystemInteractionPhaseTopology,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;

/// Renders independently schedulable action primitives for the two approved Stage-0 themes.
///
/// Each public event is synthesized from time zero by its own score-bound function. No source WAV
/// is opened and no region of an accepted compound event is copied into the result.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemInteractionAtomicActionCandidateRenderer;

impl SystemInteractionAtomicActionCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_atomic_action_renderer.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &[
            "render_data_register_action",
            "render_checksum_settle_action",
            "render_muted_contact_action",
            "render_latch_commit_action",
        ]
    }
}

impl SystemInteractionScoreDrivenRendererPort for SystemInteractionAtomicActionCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let phase = score.phases.first().ok_or_else(|| {
            SystemInteractionCandidatePipelineError::new("atomic action requires one phase")
        })?;
        if score.phases.len() != 1
            || !score.transitions.is_empty()
            || phase.phase_id != score.event_id
            || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
            || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
            || phase.noise_weight_milli != 0
            || score.frozen_noise_seed.is_some()
        {
            return Err(error(
                "score is not an independently schedulable atomic action",
            ));
        }

        let (total_duration_ms, render_function, mut left, mut right) = match (
            score.theme_id.as_str(),
            score.event_id.as_str(),
            score.engine_render_function.as_str(),
        ) {
            ("clean_digital", "data_register", "render_data_register_action") => {
                require_topology(
                    score,
                    SystemInteractionPhaseTopology::SingleContinuousAction,
                )?;
                validate_clean_phase(
                    phase,
                    "brief_registration",
                    "_render_data_register_action",
                    35,
                    155,
                )?;
                let mut left = silent_channel(260)?;
                let mut right = silent_channel(260)?;
                render_fm_action(&mut left, 35, 155, 812.0, 0.105, 0.42, -0.0004);
                render_fm_action(&mut right, 35, 155, 812.0, 0.103, 0.42, 0.0004);
                (260, "_render_data_register_action", left, right)
            }
            ("clean_digital", "checksum_settle", "render_checksum_settle_action") => {
                require_topology(
                    score,
                    SystemInteractionPhaseTopology::SingleContinuousAction,
                )?;
                validate_clean_phase(
                    phase,
                    "stable_decay",
                    "_render_checksum_settle_action",
                    35,
                    385,
                )?;
                let mut left = silent_channel(470)?;
                let mut right = silent_channel(470)?;
                render_fm_action(&mut left, 35, 385, 608.0, 0.235, 0.30, -0.0004);
                render_fm_action(&mut right, 35, 385, 608.0, 0.231, 0.30, 0.0004);
                (470, "_render_checksum_settle_action", left, right)
            }
            ("dry_tactile", "muted_contact", "render_muted_contact_action") => {
                require_topology(
                    score,
                    SystemInteractionPhaseTopology::ContinuousStateTransition,
                )?;
                validate_dry_phase(
                    phase,
                    SystemInteractionScoreSourceKind::ModalResonator,
                    "compliant_surface_compresses_and_settles",
                    "muted_contact_state",
                    "_render_muted_contact_action",
                    30,
                    210,
                )?;
                let mut mono = silent_channel(300)?;
                render_muted_contact(&mut mono, 30, 210);
                condition_active_region(&mut mono, 30, 240, 0.34);
                let left = mono.iter().map(|sample| sample * 0.997).collect();
                let right = mono.iter().map(|sample| sample * 1.003).collect();
                (300, "_render_muted_contact_action", left, right)
            }
            ("dry_tactile", "latch_commit", "render_latch_commit_action") => {
                require_topology(
                    score,
                    SystemInteractionPhaseTopology::ContinuousStateTransition,
                )?;
                validate_dry_phase(
                    phase,
                    SystemInteractionScoreSourceKind::MassSpringState,
                    "spring_latch_crosses_detent_and_seats",
                    "polymer_latch_state",
                    "_render_latch_commit_action",
                    60,
                    200,
                )?;
                let mut mono = silent_channel(320)?;
                // Thirty milliseconds of sub-threshold state preload precedes the declared
                // audible action window; it initializes the physical trajectory but is not a
                // copied or independently audible event.
                render_latch_commit(&mut mono, 30, 230);
                condition_active_region(&mut mono, 30, 260, 0.38);
                let left = mono.iter().map(|sample| sample * 0.994).collect();
                let right = mono.iter().map(|sample| sample * 1.006).collect();
                (320, "_render_latch_commit_action", left, right)
            }
            _ => {
                return Err(error(
                    "atomic action score is not in the exact renderer registry",
                ));
            }
        };

        let expected_frames = usize::try_from(total_duration_ms * 48)
            .map_err(|_| error("atomic action duration overflow"))?;
        if left.len() != expected_frames || right.len() != expected_frames {
            return Err(error(
                "atomic action renderer emitted an unexpected duration",
            ));
        }
        remove_dc_and_fade_edges(&mut left);
        remove_dc_and_fade_edges(&mut right);
        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!("system_interaction_atomic_action_renderer.rs")
                .to_vec(),
            phase_audits: vec![SystemInteractionEnginePhaseAuditV1 {
                phase_id: phase.phase_id.clone(),
                render_functions: vec![render_function.to_owned()],
                observed_noise_weight_milli: 0,
            }],
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

fn require_topology(
    score: &SystemInteractionEventScoreV1,
    expected: SystemInteractionPhaseTopology,
) -> Result<(), SystemInteractionCandidatePipelineError> {
    if score.phase_topology != expected {
        return Err(error("atomic action phase topology is not exact"));
    }
    Ok(())
}

fn validate_clean_phase(
    phase: &SystemInteractionEventScorePhaseV1,
    material_motion: &str,
    render_function: &str,
    start_ms: u32,
    duration_ms: u32,
) -> Result<(), SystemInteractionCandidatePipelineError> {
    if phase.causal_role != "action"
        || phase.source_kind != SystemInteractionScoreSourceKind::FmOperatorGraph
        || phase.material_motion != material_motion
        || phase.state_model_id.is_some()
        || phase.start_ms != start_ms
        || phase.duration_ms != duration_ms
        || phase.render_functions != [render_function]
    {
        return Err(error("clean-digital atomic action score is not exact"));
    }
    Ok(())
}

fn validate_dry_phase(
    phase: &SystemInteractionEventScorePhaseV1,
    source_kind: SystemInteractionScoreSourceKind,
    material_motion: &str,
    state_model_id: &str,
    render_function: &str,
    start_ms: u32,
    duration_ms: u32,
) -> Result<(), SystemInteractionCandidatePipelineError> {
    if phase.causal_role != "action"
        || phase.source_kind != source_kind
        || phase.material_motion != material_motion
        || phase.state_model_id.as_deref() != Some(state_model_id)
        || phase.start_ms != start_ms
        || phase.duration_ms != duration_ms
        || phase.render_functions != [render_function]
    {
        return Err(error("dry-tactile atomic action score is not exact"));
    }
    Ok(())
}

fn silent_channel(duration_ms: u32) -> Result<Vec<f64>, SystemInteractionCandidatePipelineError> {
    let frames = usize::try_from(duration_ms.saturating_mul(48))
        .map_err(|_| error("atomic action duration overflow"))?;
    Ok(vec![0.0; frames])
}

fn render_fm_action(
    samples: &mut [f64],
    start_ms: u32,
    duration_ms: u32,
    carrier_hz: f64,
    amplitude: f64,
    modulation_index: f64,
    detune: f64,
) {
    let start = frame(start_ms);
    let duration_frames = frame(duration_ms);
    let end = start.saturating_add(duration_frames).min(samples.len());
    let carrier = carrier_hz * (1.0 + detune);
    let modulator = carrier * 1.503;
    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = offset as f64 / duration_frames.max(1) as f64;
        let attack = smoothstep((age / 0.0045).clamp(0.0, 1.0));
        let envelope = attack * (-5.3 * progress).exp();
        let index = modulation_index * (-7.5 * progress).exp() + 0.04;
        let modulator_sample = (TAU * modulator * age + 0.18).sin();
        *sample += amplitude * envelope * (TAU * carrier * age + index * modulator_sample).sin();
    }
}

#[derive(Debug, Clone, Copy)]
struct DampedMode {
    previous: f64,
    previous_previous: f64,
}

impl DampedMode {
    const fn new() -> Self {
        Self {
            previous: 0.0,
            previous_previous: 0.0,
        }
    }

    fn advance(&mut self, frequency_hz: f64, decay_seconds: f64, excitation: f64) -> f64 {
        let radius = (-1.0 / (decay_seconds * f64::from(SAMPLE_RATE_HZ))).exp();
        let coefficient = 2.0 * radius * (TAU * frequency_hz / f64::from(SAMPLE_RATE_HZ)).cos();
        let next =
            coefficient * self.previous - radius * radius * self.previous_previous + excitation;
        let velocity = next - self.previous;
        self.previous_previous = self.previous;
        self.previous = next;
        velocity
    }
}

fn render_muted_contact(samples: &mut [f64], start_ms: u32, duration_ms: u32) {
    let start = frame(start_ms);
    let end = start.saturating_add(frame(duration_ms)).min(samples.len());
    let mut modes = [DampedMode::new(); 4];
    let mut previous_compression = 0.0;
    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = offset as f64 / frame(duration_ms).max(1) as f64;
        // One compliant body compresses over 48 ms and releases its stored energy into a damped
        // surface. This is one contact trajectory, not a click pasted in front of a ring.
        let compression = if age < 0.048 {
            smoothstep((age / 0.048).clamp(0.0, 1.0))
        } else {
            (-22.0 * (age - 0.048)).exp()
        };
        let compression_velocity = compression - previous_compression;
        previous_compression = compression;
        let surface_flex = 0.76 * modes[0].advance(238.0, 0.095, compression_velocity)
            + 0.50 * modes[1].advance(421.0, 0.074, compression_velocity)
            + 0.24 * modes[2].advance(703.0, 0.048, compression_velocity)
            + 0.08 * modes[3].advance(1_090.0, 0.030, compression_velocity);
        let contact_pad =
            0.22 * compression * (TAU * (158.0 + 12.0 * (1.0 - progress)) * age).sin();
        *sample = 30.0 * surface_flex + contact_pad;
    }
}

fn render_latch_commit(samples: &mut [f64], start_ms: u32, duration_ms: u32) {
    let start = frame(start_ms);
    let end = start.saturating_add(frame(duration_ms)).min(samples.len());
    let mut body_modes = [DampedMode::new(); 3];
    let mut seat_modes = [DampedMode::new(); 4];
    let mut previous_position = 0.0;
    let mut previous_snap = 0.0;
    let mut previous_seat = 0.0;
    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let drive = smoothstep((age / 0.125).clamp(0.0, 1.0));
        // The lever first travels under load, then crosses its detent, then seats once. All three
        // observables derive from the same monotonic position state.
        let detent = smoothstep(((drive - 0.54) / 0.12).clamp(0.0, 1.0));
        let position = 0.58 * drive + 0.42 * detent;
        let velocity = position - previous_position;
        previous_position = position;
        let snap = (detent * (1.0 - detent) * 4.0).powi(2);
        let snap_velocity = snap - previous_snap;
        previous_snap = snap;
        let seat = smoothstep(((position - 0.93) / 0.07).clamp(0.0, 1.0));
        let seat_velocity = seat - previous_seat;
        previous_seat = seat;

        let pretravel = 0.82 * body_modes[0].advance(310.0, 0.048, velocity)
            + 0.38 * body_modes[1].advance(548.0, 0.036, velocity)
            + 0.13 * body_modes[2].advance(890.0, 0.024, velocity);
        let travel_contact = 0.140
            * smoothstep((age / 0.010).clamp(0.0, 1.0))
            * (1.0 - 0.82 * detent)
            * ((TAU * (336.0 + 18.0 * position) * age).sin()
                + 0.31 * (TAU * (587.0 + 27.0 * position) * age + 0.21).sin());
        let closure_excitation = 1.8 * snap_velocity + 3.2 * seat_velocity;
        let closure = 0.90 * seat_modes[0].advance(520.0, 0.052, closure_excitation)
            + 0.52 * seat_modes[1].advance(860.0, 0.039, closure_excitation)
            + 0.23 * seat_modes[2].advance(1_360.0, 0.026, closure_excitation)
            + 0.07 * seat_modes[3].advance(2_080.0, 0.015, closure_excitation);
        *sample = 42.0 * pretravel + travel_contact + 16.0 * closure;
    }
}

fn condition_active_region(samples: &mut [f64], start_ms: u32, end_ms: u32, target_peak: f64) {
    let start = frame(start_ms);
    let end = frame(end_ms).min(samples.len());
    if start >= end {
        return;
    }
    let peak = samples[start..end]
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0_f64, f64::max);
    if peak > 0.0 {
        let gain = target_peak / peak;
        for sample in &mut samples[start..end] {
            *sample *= gain;
        }
    }
}

fn remove_dc_and_fade_edges(samples: &mut [f64]) {
    let mean = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
    for sample in samples.iter_mut() {
        *sample -= mean;
    }
    let fade_frames = 144.min(samples.len() / 2);
    for index in 0..fade_frames {
        let gain = index as f64 / fade_frames.max(1) as f64;
        samples[index] *= gain;
        let tail = samples.len() - 1 - index;
        samples[tail] *= gain;
    }
}

fn frame(milliseconds: u32) -> usize {
    usize::try_from(milliseconds.saturating_mul(48)).expect("bounded system-sound duration")
}

fn smoothstep(value: f64) -> f64 {
    value * value * (3.0 - 2.0 * value)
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

fn error(message: impl Into<String>) -> SystemInteractionCandidatePipelineError {
    SystemInteractionCandidatePipelineError::new(message)
}
