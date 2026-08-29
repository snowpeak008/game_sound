use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnergyRelation,
    SystemInteractionEnginePhaseAuditV1, SystemInteractionEventScoreV1,
    SystemInteractionPhaseEntryBehavior, SystemInteractionPhaseTopology,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const TOTAL_DURATION_MS: u32 = 340;
const ACTIVE_START_MS: u32 = 30;
const ACTIVE_END_MS: u32 = 270;

/// The Batch 62 over-center mechanism with one architectural correction: modal displacement stays
/// internal, while the emitted waveform is the modal surface velocity that can radiate into air.
#[derive(Debug, Clone, Copy, Default)]
pub struct DryTactileToggleRadiatingCandidateRenderer;

impl DryTactileToggleRadiatingCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_dry_toggle_radiating.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_toggle_over_center_radiating_contact"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for DryTactileToggleRadiatingCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        if score.theme_id != "dry_tactile"
            || score.event_id != "toggle_engaged"
            || score.anchor_event_id != "item_docked"
            || score.engine_render_function != "render_toggle_over_center_radiating_contact"
            || score.phase_topology != SystemInteractionPhaseTopology::ContinuousStateTransition
            || score.phases.len() != 2
            || score.transitions.len() != 1
            || score.phases.iter().any(|phase| {
                phase.source_kind != SystemInteractionScoreSourceKind::MassSpringState
                    || phase.state_model_id.as_deref() != Some("over_center_switch_state")
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_over_center_radiating_state"]
            })
            || score.phases[0].phase_id != "control_press"
            || score.phases[0].causal_role != "press"
            || score.phases[0].material_motion != "polymer_control_pretravel"
            || score.phases[0].source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
            || score.phases[0].entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
            || score.phases[0].start_ms != 30
            || score.phases[0].duration_ms != 120
            || score.phases[1].phase_id != "detent_engage"
            || score.phases[1].causal_role != "latch"
            || score.phases[1].material_motion != "lever_snaps_and_seats"
            || score.phases[1].source_role != SystemInteractionScoreSourceRole::Closure
            || score.phases[1].entry_behavior
                != SystemInteractionPhaseEntryBehavior::ContinuousTransfer
            || score.phases[1].start_ms != 150
            || score.phases[1].duration_ms != 120
            || score.transitions[0].from != "control_press"
            || score.transitions[0].to != "detent_engage"
            || score.transitions[0].energy_relation
                != SystemInteractionEnergyRelation::ContinuousTransfer
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "candidate score is not supported by the radiating over-center registry",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("candidate duration overflow")
        })?;
        let mut mono = vec![0.0_f64; frame_count];
        render_radiating_over_center_switch(&mut mono);
        condition_active_region(
            &mut mono,
            usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded active start"),
            usize::try_from(ACTIVE_END_MS.saturating_mul(48)).expect("bounded active end"),
            0.398_107_170_553_497_2,
        );
        let left = mono.iter().map(|sample| sample * 0.994).collect::<Vec<_>>();
        let right = mono.iter().map(|sample| sample * 1.006).collect::<Vec<_>>();

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_dry_toggle_radiating.rs"
            )
            .to_vec(),
            phase_audits: score
                .phases
                .iter()
                .map(|phase| SystemInteractionEnginePhaseAuditV1 {
                    phase_id: phase.phase_id.clone(),
                    render_functions: vec!["_over_center_radiating_state".to_owned()],
                    observed_noise_weight_milli: 0,
                })
                .collect(),
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct RadiatingModalState {
    previous_displacement: f64,
    previous_previous_displacement: f64,
}

impl RadiatingModalState {
    const fn new() -> Self {
        Self {
            previous_displacement: 0.0,
            previous_previous_displacement: 0.0,
        }
    }

    fn advance_surface_velocity(
        &mut self,
        frequency_hz: f64,
        decay_seconds: f64,
        excitation: f64,
    ) -> f64 {
        let radius = (-1.0 / (decay_seconds * f64::from(SAMPLE_RATE_HZ))).exp();
        let coefficient = 2.0 * radius * (TAU * frequency_hz / f64::from(SAMPLE_RATE_HZ)).cos();
        let next_displacement = coefficient * self.previous_displacement
            - radius * radius * self.previous_previous_displacement
            + excitation;
        let surface_velocity = next_displacement - self.previous_displacement;
        self.previous_previous_displacement = self.previous_displacement;
        self.previous_displacement = next_displacement;
        surface_velocity
    }
}

fn render_radiating_over_center_switch(samples: &mut [f64]) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded start");
    let end = usize::try_from(ACTIVE_END_MS.saturating_mul(48))
        .expect("bounded end")
        .min(samples.len());
    let sample_rate = f64::from(SAMPLE_RATE_HZ);
    let time_step = 1.0 / sample_rate;
    let mut position = 0.0_f64;
    let mut velocity = 0.0_f64;
    let mut previous_contact_force = 0.0_f64;
    let mut previous_stop_force = 0.0_f64;
    let mut press_modes = [RadiatingModalState::new(); 3];
    let mut detent_modes = [RadiatingModalState::new(); 4];

    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let age = offset as f64 / sample_rate;
        let normalized_drive = (age / 0.180).clamp(0.0, 1.0);
        let drive = normalized_drive;
        let drive_velocity = if age < 0.180 { 1.0 / 0.180 } else { 0.0 };

        let coupling_force = 2_400.0 * (drive - position);
        let over_center_force = -10_000.0 * position * (position - 0.52) * (position - 1.0);
        let acceleration = coupling_force + over_center_force - 70.0 * velocity;
        velocity += acceleration * time_step;
        position = (position + velocity * time_step).clamp(-0.02, 1.04);

        let surface_profile = 1.0
            + 0.055 * (TAU * (3.0 * position + 0.08)).sin()
            + 0.025 * (TAU * (7.0 * position + 0.21)).sin();
        let contact_force = (drive - position).max(0.0) * surface_profile;
        let contact_change = contact_force - previous_contact_force;
        previous_contact_force = contact_force;
        let stop_force = (position - 0.955).max(0.0) * (1.0 + 0.03 * drive_velocity);
        let stop_change = stop_force - previous_stop_force;
        previous_stop_force = stop_force;

        let contact_motion = drive_velocity
            * (0.64 * (TAU * (17.0 * position + 0.11)).sin()
                + 0.23 * (TAU * (29.0 * position + 0.31)).sin());
        let press_excitation = 15.0 * contact_change + 0.002 * contact_motion;
        let detent_excitation = 0.000_015 * acceleration + 0.60 * stop_change;
        let press = press_modes[0].advance_surface_velocity(460.0, 0.022, press_excitation)
            + 0.52 * press_modes[1].advance_surface_velocity(790.0, 0.016, press_excitation)
            + 0.22 * press_modes[2].advance_surface_velocity(1_280.0, 0.010, press_excitation);
        let detent = detent_modes[0].advance_surface_velocity(610.0, 0.030, detent_excitation)
            + 0.58 * detent_modes[1].advance_surface_velocity(980.0, 0.022, detent_excitation)
            + 0.27 * detent_modes[2].advance_surface_velocity(1_540.0, 0.014, detent_excitation)
            + 0.10 * detent_modes[3].advance_surface_velocity(2_260.0, 0.008, detent_excitation);

        let pretravel_weight =
            (1.0 - smoothstep(((position - 0.38) / 0.24).clamp(0.0, 1.0))).mul_add(0.72, 0.28);
        let snap_weight = smoothstep(((position - 0.30) / 0.36).clamp(0.0, 1.0));
        *sample = 0.90 * pretravel_weight * press + 0.76 * snap_weight * detent;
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
    let count = 240.min(active.len() / 2);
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
