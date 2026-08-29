use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScoreV1, SystemInteractionPhaseEntryBehavior,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const TOTAL_DURATION_MS: u32 = 340;
const ACTIVE_START_MS: u32 = 35;

#[derive(Debug, Clone, Copy, Default)]
pub struct DryTactileToggleSnapCandidateRenderer;

impl DryTactileToggleSnapCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_dry_toggle_snap.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_toggle_bistable_snap"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for DryTactileToggleSnapCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        if score.theme_id != "dry_tactile"
            || score.event_id != "toggle_engaged"
            || score.anchor_event_id != "item_docked"
            || score.engine_render_function != "render_toggle_bistable_snap"
            || score.phases.len() != 2
            || score.phases.iter().any(|phase| {
                phase.source_kind != SystemInteractionScoreSourceKind::MassSpringState
                    || phase.state_model_id.as_deref() != Some("bistable_toggle_lever")
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_bistable_lever"]
            })
            || score.phases[0].phase_id != "control_press"
            || score.phases[0].source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
            || score.phases[0].entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
            || score.phases[0].start_ms != 35
            || score.phases[0].duration_ms != 55
            || score.phases[1].phase_id != "detent_engage"
            || score.phases[1].source_role != SystemInteractionScoreSourceRole::Closure
            || score.phases[1].entry_behavior
                != SystemInteractionPhaseEntryBehavior::ContinuousTransfer
            || score.phases[1].start_ms != 90
            || score.phases[1].duration_ms != 110
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "candidate score is not supported by the dry-tactile snap registry",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("candidate duration overflow")
        })?;
        let mut mono = vec![0.0_f64; frame_count];
        render_bistable_lever(&mut mono);
        remove_dc_and_normalize(&mut mono, 0.421_696_503_428_582_2);
        let left = mono.iter().map(|sample| sample * 0.996).collect::<Vec<_>>();
        let right = mono.iter().map(|sample| sample * 1.004).collect::<Vec<_>>();

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_dry_toggle_snap.rs"
            )
            .to_vec(),
            phase_audits: score
                .phases
                .iter()
                .map(|phase| SystemInteractionEnginePhaseAuditV1 {
                    phase_id: phase.phase_id.clone(),
                    render_functions: vec!["_bistable_lever".to_owned()],
                    observed_noise_weight_milli: 0,
                })
                .collect(),
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct ModalState {
    previous: f64,
    previous_previous: f64,
}

impl ModalState {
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
        self.previous_previous = self.previous;
        self.previous = next;
        next
    }
}

fn render_bistable_lever(samples: &mut [f64]) {
    let start = usize::try_from(ACTIVE_START_MS.saturating_mul(48)).expect("bounded snap start");
    let motion_frames = usize::try_from(72_u32.saturating_mul(48)).expect("bounded motion");
    let active_end = usize::try_from(200_u32.saturating_mul(48)).expect("bounded active end");
    let end = active_end.min(samples.len());
    let mut previous_force = 0.0_f64;
    let mut modes = [ModalState::new(); 4];
    let frequencies = [360.0_f64, 690.0, 1_180.0, 2_060.0];
    let decays = [0.038_f64, 0.027, 0.018, 0.010];
    let gains = [0.42_f64, 0.34, 0.20, 0.08];

    for (offset, sample) in samples[start..end].iter_mut().enumerate() {
        let motion = (offset as f64 / motion_frames.max(1) as f64).clamp(0.0, 1.0);
        let lever_position = -1.0 + 2.0 * smoothstep(motion);
        let lever_velocity = 4.0 * motion * (1.0 - motion);
        let initial_flex = (-motion * 22.0).exp() * 0.24;
        let detent_release = (-((lever_position / 0.24).powi(2))).exp() * lever_velocity;
        let seating_pressure = (-(((motion - 0.82) / 0.13).powi(2))).exp() * 0.13;
        let physical_force = initial_flex + detent_release + seating_pressure;
        let force_change = physical_force - previous_force;
        previous_force = physical_force;

        let mut body = 0.0_f64;
        for (((mode, frequency), decay), gain) in
            modes.iter_mut().zip(frequencies).zip(decays).zip(gains)
        {
            body += gain * mode.advance(frequency, decay, force_change);
        }
        *sample = body;
    }
}

fn smoothstep(value: f64) -> f64 {
    value * value * (3.0 - 2.0 * value)
}

fn remove_dc_and_normalize(samples: &mut [f64], target_peak: f64) {
    let mean = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
    for sample in samples.iter_mut() {
        *sample -= mean;
    }
    let peak = samples
        .iter()
        .map(|sample| sample.abs())
        .fold(0.0_f64, f64::max);
    if peak > 0.0 {
        let gain = target_peak / peak;
        for sample in samples {
            *sample *= gain;
        }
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
