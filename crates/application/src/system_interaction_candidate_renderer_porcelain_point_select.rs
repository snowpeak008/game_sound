use std::f64::consts::{PI, TAU};

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnergyRelation,
    SystemInteractionEnginePhaseAuditV1, SystemInteractionEventScoreV1,
    SystemInteractionPhaseEntryBehavior, SystemInteractionPhaseTopology,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const OVERSAMPLE: usize = 4;
const TOTAL_DURATION_MS: u32 = 96;
const CONTACT_START_MS: u32 = 2;
const CONTACT_DURATION_MS: u32 = 6;
const SETTLE_START_MS: u32 = 8;
const SETTLE_DURATION_MS: u32 = 74;
const TARGET_PEAK: f64 = 0.27;
const CONTACT_RADIATION_TRANSMISSION: f64 = 0.90;

/// Root renderer for a light porcelain contact whose plate energy settles in place.
///
/// One band-limited pin force initializes an inharmonic circular-plate model. The second score
/// phase continues those exact modal states without another excitation. This keeps the brief
/// contact and its restrained tail causally connected instead of layering a decorative chime.
#[derive(Debug, Clone, Copy, Default)]
pub struct PorcelainPointMenuSelectRootRenderer;

impl PorcelainPointMenuSelectRootRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_porcelain_point_select.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_porcelain_point_menu_item_selected"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for PorcelainPointMenuSelectRootRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let contact = score.phases.first();
        let settle = score.phases.get(1);
        let transition = score.transitions.first();
        if score.theme_id != "porcelain_point"
            || score.event_id != "menu_item_selected"
            || score.anchor_event_id != score.event_id
            || score.engine_render_function != "render_porcelain_point_menu_item_selected"
            || score.phase_topology != SystemInteractionPhaseTopology::SeparatedMarkThenSettle
            || score.phases.len() != 2
            || score.transitions.len() != 1
            || !score.declared_topology_change_dimensions.is_empty()
            || score.frozen_noise_seed.is_some()
            || contact.is_none_or(|phase| {
                phase.phase_id != "porcelain_pin_contact"
                    || phase.causal_role != "contact"
                    || phase.source_kind != SystemInteractionScoreSourceKind::ImpulseExcitation
                    || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
                    || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
                    || phase.material_motion != "pin_touches_porcelain_plate"
                    || phase.state_model_id.as_deref() != Some("porcelain_point_contact_state")
                    || phase.start_ms != CONTACT_START_MS
                    || phase.duration_ms != CONTACT_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_render_porcelain_pin_contact"]
            })
            || settle.is_none_or(|phase| {
                phase.phase_id != "porcelain_plate_settle"
                    || phase.causal_role != "settle"
                    || phase.source_kind != SystemInteractionScoreSourceKind::ModalResonator
                    || phase.source_role != SystemInteractionScoreSourceRole::Closure
                    || phase.entry_behavior
                        != SystemInteractionPhaseEntryBehavior::ContinuousTransfer
                    || phase.material_motion != "plate_energy_damps_in_place"
                    || phase.state_model_id.as_deref() != Some("porcelain_point_contact_state")
                    || phase.start_ms != SETTLE_START_MS
                    || phase.duration_ms != SETTLE_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_integrate_porcelain_plate_settle"]
            })
            || transition.is_none_or(|transition| {
                transition.from != "porcelain_pin_contact"
                    || transition.to != "porcelain_plate_settle"
                    || transition.energy_relation
                        != SystemInteractionEnergyRelation::ContinuousTransfer
            })
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "score is not the frozen porcelain-point root selection event",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("porcelain-point duration overflow")
        })?;
        let mut left = vec![0.0_f64; frame_count];
        let mut right = vec![0.0_f64; frame_count];
        let mut plate = PorcelainPlateState::default();
        render_porcelain_pin_contact(&mut left, &mut right, &mut plate);
        integrate_porcelain_plate_settle(&mut left, &mut right, &mut plate);
        condition_active_region(&mut left, &mut right, TARGET_PEAK);

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_porcelain_point_select.rs"
            )
            .to_vec(),
            phase_audits: vec![
                SystemInteractionEnginePhaseAuditV1 {
                    phase_id: "porcelain_pin_contact".to_owned(),
                    render_functions: vec!["_render_porcelain_pin_contact".to_owned()],
                    observed_noise_weight_milli: 0,
                },
                SystemInteractionEnginePhaseAuditV1 {
                    phase_id: "porcelain_plate_settle".to_owned(),
                    render_functions: vec!["_integrate_porcelain_plate_settle".to_owned()],
                    observed_noise_weight_milli: 0,
                },
            ],
            wav_bytes: encode_pcm24_stereo(&left, &right),
        })
    }
}

#[derive(Debug, Default)]
struct PorcelainPlateState {
    position: [f64; 4],
    velocity: [f64; 4],
}

fn render_porcelain_pin_contact(
    left: &mut [f64],
    right: &mut [f64],
    plate: &mut PorcelainPlateState,
) {
    let start = usize::try_from(CONTACT_START_MS.saturating_mul(48)).expect("bounded start");
    let frames =
        usize::try_from(CONTACT_DURATION_MS.saturating_mul(48)).expect("bounded contact duration");
    let end = start
        .saturating_add(frames)
        .min(left.len())
        .min(right.len());
    let sub_rate = f64::from(SAMPLE_RATE_HZ) * OVERSAMPLE as f64;
    let time_step = 1.0 / sub_rate;

    for (frame_offset, (left_sample, right_sample)) in left[start..end]
        .iter_mut()
        .zip(&mut right[start..end])
        .enumerate()
    {
        let mut left_accumulator = 0.0_f64;
        let mut right_accumulator = 0.0_f64;
        for substep in 0..OVERSAMPLE {
            let sub_index = frame_offset.saturating_mul(OVERSAMPLE) + substep;
            let age = sub_index as f64 / sub_rate;
            let force = if age < 0.00115 {
                (PI * age / 0.00115).sin().powi(2)
            } else {
                0.0
            };
            step_porcelain_plate(plate, force, time_step);
            let direct_contact = 0.002 * force;
            left_accumulator += direct_contact
                + CONTACT_RADIATION_TRANSMISSION * radiate_plate(plate, [0.58, -0.30, 0.17, -0.07]);
            right_accumulator += direct_contact
                + CONTACT_RADIATION_TRANSMISSION * radiate_plate(plate, [0.58, -0.28, 0.15, -0.08]);
        }
        *left_sample = left_accumulator / OVERSAMPLE as f64;
        *right_sample = right_accumulator / OVERSAMPLE as f64;
    }
}

fn integrate_porcelain_plate_settle(
    left: &mut [f64],
    right: &mut [f64],
    plate: &mut PorcelainPlateState,
) {
    let start = usize::try_from(SETTLE_START_MS.saturating_mul(48)).expect("bounded start");
    let frames =
        usize::try_from(SETTLE_DURATION_MS.saturating_mul(48)).expect("bounded settle duration");
    let end = start
        .saturating_add(frames)
        .min(left.len())
        .min(right.len());
    let time_step = 1.0 / (f64::from(SAMPLE_RATE_HZ) * OVERSAMPLE as f64);

    for (left_sample, right_sample) in left[start..end].iter_mut().zip(&mut right[start..end]) {
        let mut left_accumulator = 0.0_f64;
        let mut right_accumulator = 0.0_f64;
        for _ in 0..OVERSAMPLE {
            step_porcelain_plate(plate, 0.0, time_step);
            left_accumulator += radiate_plate(plate, [0.58, -0.30, 0.17, -0.07]);
            right_accumulator += radiate_plate(plate, [0.58, -0.28, 0.15, -0.08]);
        }
        *left_sample = left_accumulator / OVERSAMPLE as f64;
        *right_sample = right_accumulator / OVERSAMPLE as f64;
    }
}

fn step_porcelain_plate(plate: &mut PorcelainPlateState, force: f64, time_step: f64) {
    // Ratios are deliberately inharmonic and the upper modes damp fastest. The modal weights
    // come from one off-centre contact position rather than a pitched chord.
    let frequencies_hz = [1_085.0_f64, 1_823.0, 2_947.0, 4_371.0];
    let damping = [0.006_f64, 0.010, 0.025, 0.050];
    let contact_weights = [1.0_f64, -0.62, 0.36, -0.14];
    for mode in 0..frequencies_hz.len() {
        let omega = TAU * frequencies_hz[mode];
        let acceleration = 130_000_000.0 * contact_weights[mode] * force
            - 2.0 * damping[mode] * omega * plate.velocity[mode]
            - omega.powi(2) * plate.position[mode];
        plate.velocity[mode] += acceleration * time_step;
        plate.position[mode] += plate.velocity[mode] * time_step;
    }
}

fn radiate_plate(plate: &PorcelainPlateState, weights: [f64; 4]) -> f64 {
    plate
        .velocity
        .iter()
        .zip(weights)
        .map(|(velocity, weight)| velocity * weight * 0.000_035)
        .sum()
}

fn condition_active_region(left: &mut [f64], right: &mut [f64], target_peak: f64) {
    let start = usize::try_from(CONTACT_START_MS.saturating_mul(48)).expect("bounded start");
    let end_ms = SETTLE_START_MS.saturating_add(SETTLE_DURATION_MS);
    let end = usize::try_from(end_ms.saturating_mul(48))
        .expect("bounded end")
        .min(left.len())
        .min(right.len());
    let left_active = &mut left[start..end];
    let right_active = &mut right[start..end];
    remove_mean(left_active);
    remove_mean(right_active);
    let peak = left_active
        .iter()
        .chain(right_active.iter())
        .map(|sample| sample.abs())
        .fold(0.0_f64, f64::max);
    if peak > 0.0 && peak.is_finite() {
        let gain = target_peak / peak;
        for sample in left_active.iter_mut().chain(right_active.iter_mut()) {
            *sample *= gain;
        }
    }
    apply_boundary_fades(left_active, 48, 240);
    apply_boundary_fades(right_active, 48, 240);
}

fn remove_mean(samples: &mut [f64]) {
    let mean = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
    for sample in samples {
        *sample -= mean;
    }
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
    for (left_sample, right_sample) in left.iter().zip(right) {
        for sample in [left_sample, right_sample] {
            let value = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
            bytes.extend_from_slice(&value.to_le_bytes()[..3]);
        }
    }
    bytes
}
