use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnginePhaseAuditV1,
    SystemInteractionEventScoreV1, SystemInteractionPhaseEntryBehavior,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const TOTAL_DURATION_MS: u32 = 445;

/// Score-bound renderer for the first real dry-tactile expansion candidate.
///
/// The two declared phases are observations of one continuous lever-and-detent state model. The
/// closure is therefore not synthesized as an unrelated second hit, and no noise stream is used as
/// a stand-in for a physical material.
#[derive(Debug, Clone, Copy, Default)]
pub struct DryTactileToggleCandidateRenderer;

impl DryTactileToggleCandidateRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_dry_toggle.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_toggle_engaged_v2"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for DryTactileToggleCandidateRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        if score.theme_id != "dry_tactile"
            || score.event_id != "toggle_engaged"
            || score.anchor_event_id != "item_docked"
            || score.engine_render_function != "render_toggle_engaged_v2"
            || score.phases.len() != 2
            || score.phases.iter().any(|phase| {
                phase.source_kind != SystemInteractionScoreSourceKind::MassSpringState
                    || phase.state_model_id.as_deref() != Some("toggle_lever_state")
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_toggle_state_body"]
            })
            || score.phases[0].phase_id != "control_press"
            || score.phases[0].source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
            || score.phases[0].entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
            || score.phases[0].start_ms != 20
            || score.phases[0].duration_ms != 235
            || score.phases[1].phase_id != "detent_engage"
            || score.phases[1].source_role != SystemInteractionScoreSourceRole::Closure
            || score.phases[1].entry_behavior
                != SystemInteractionPhaseEntryBehavior::ContinuousTransfer
            || score.phases[1].start_ms != 255
            || score.phases[1].duration_ms != 170
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "candidate score is not supported by the dry-tactile renderer registry",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("candidate duration overflow")
        })?;
        let mut left = vec![0.0_f64; frame_count];
        let mut right = vec![0.0_f64; frame_count];
        render_toggle_state(&mut left, 0.995);
        render_toggle_state(&mut right, 1.005);

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_dry_toggle.rs"
            )
            .to_vec(),
            phase_audits: score
                .phases
                .iter()
                .map(|phase| SystemInteractionEnginePhaseAuditV1 {
                    phase_id: phase.phase_id.clone(),
                    render_functions: vec!["_toggle_state_body".to_owned()],
                    observed_noise_weight_milli: 0,
                })
                .collect(),
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

fn render_toggle_state(channel: &mut [f64], channel_gain: f64) {
    let start = usize::try_from(20_u32 * 48).expect("bounded toggle start");
    let active_frames = usize::try_from(405_u32 * 48).expect("bounded toggle duration");
    let end = start.saturating_add(active_frames).min(channel.len());
    let mut body_phase = 0.0_f64;

    for (offset, sample) in channel[start..end].iter_mut().enumerate() {
        let age = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = offset as f64 / active_frames.max(1) as f64;
        let crossing = 0.58_f64;
        let press = smoothstep((progress / crossing).min(1.0));
        let settle_progress = ((progress - crossing) / (1.0 - crossing)).clamp(0.0, 1.0);
        let detent_overshoot = if progress < crossing {
            0.0
        } else {
            (-7.5 * settle_progress).exp() * (TAU * 2.2 * settle_progress).sin()
        };
        let lever_position = if progress < crossing {
            press
        } else {
            1.0 + 0.075 * detent_overshoot
        };

        let body_hz = 176.0 + 34.0 * lever_position;
        body_phase += TAU * body_hz / f64::from(SAMPLE_RATE_HZ);

        let attack = (age / 0.008).min(1.0);
        let release = ((1.0 - progress) / 0.30).clamp(0.0, 1.0);
        let travel_energy = 0.30 + 0.70 * (1.0 - press * 0.72);
        let integrated_detent = if progress < crossing {
            0.0
        } else {
            0.08 * (-8.0 * settle_progress).exp()
        };
        let envelope =
            attack * release * (0.12 * (0.78 + 0.22 * travel_energy) + integrated_detent);
        let body = body_phase.sin()
            + 0.34 * (2.0 * body_phase + 0.12).sin()
            + 0.12 * (3.0 * body_phase + 0.26).sin();
        *sample = channel_gain * envelope * body;
    }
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
