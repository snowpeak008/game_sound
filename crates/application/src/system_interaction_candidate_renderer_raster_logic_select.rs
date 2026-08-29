use std::f64::consts::TAU;

use crate::{
    SystemInteractionCandidatePipelineError, SystemInteractionEnergyRelation,
    SystemInteractionEnginePhaseAuditV1, SystemInteractionEventScoreV1,
    SystemInteractionPhaseEntryBehavior, SystemInteractionPhaseTopology,
    SystemInteractionScoreDrivenRenderV1, SystemInteractionScoreDrivenRendererPort,
    SystemInteractionScoreSourceKind, SystemInteractionScoreSourceRole,
};

const SAMPLE_RATE_HZ: u32 = 48_000;
const OVERSAMPLE: usize = 4;
const TOTAL_DURATION_MS: u32 = 72;
const ADDRESS_START_MS: u32 = 2;
const ADDRESS_DURATION_MS: u32 = 14;
const LATCH_START_MS: u32 = 16;
const LATCH_DURATION_MS: u32 = 36;
const TARGET_PEAK: f64 = 0.27;

/// Root renderer for a raster-logic selection cell.
///
/// A single Gray-code address edge charges a switched-capacitor cell. At the phase boundary the
/// exact stored charge is connected to a damped latch network and quenched. Audio is the current
/// radiated by that electrical state transition; there is no free-running pulse oscillator,
/// quantized gain envelope, bitcrusher, random layer, melody, or rejected reference audio.
#[derive(Debug, Clone, Copy, Default)]
pub struct RasterLogicMenuSelectRootRenderer;

impl RasterLogicMenuSelectRootRenderer {
    #[must_use]
    pub fn source_sha256() -> String {
        crate::music_arrangement::sha256_hex(include_bytes!(
            "system_interaction_candidate_renderer_raster_logic_select.rs"
        ))
    }

    #[must_use]
    pub const fn supported_render_functions() -> &'static [&'static str] {
        &["render_raster_logic_menu_item_selected"]
    }
}

impl SystemInteractionScoreDrivenRendererPort for RasterLogicMenuSelectRootRenderer {
    fn render_score(
        &self,
        score: &SystemInteractionEventScoreV1,
    ) -> Result<SystemInteractionScoreDrivenRenderV1, SystemInteractionCandidatePipelineError> {
        let address = score.phases.first();
        let latch = score.phases.get(1);
        let transition = score.transitions.first();
        if score.theme_id != "raster_logic"
            || score.event_id != "menu_item_selected"
            || score.anchor_event_id != score.event_id
            || score.engine_render_function != "render_raster_logic_menu_item_selected"
            || score.phase_topology != SystemInteractionPhaseTopology::ContinuousStateTransition
            || score.phases.len() != 2
            || score.transitions.len() != 1
            || !score.declared_topology_change_dimensions.is_empty()
            || score.frozen_noise_seed.is_some()
            || address.is_none_or(|phase| {
                phase.phase_id != "gray_cell_address"
                    || phase.causal_role != "address"
                    || phase.source_kind != SystemInteractionScoreSourceKind::SwitchedCircuitState
                    || phase.source_role != SystemInteractionScoreSourceRole::PrimaryCausalBody
                    || phase.entry_behavior != SystemInteractionPhaseEntryBehavior::Onset
                    || phase.material_motion != "gray_cell_charge_transfer"
                    || phase.state_model_id.as_deref() != Some("raster_selection_cell_state")
                    || phase.start_ms != ADDRESS_START_MS
                    || phase.duration_ms != ADDRESS_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_clock_gray_cell_charge"]
            })
            || latch.is_none_or(|phase| {
                phase.phase_id != "latch_charge_quench"
                    || phase.causal_role != "latch"
                    || phase.source_kind != SystemInteractionScoreSourceKind::SwitchedCircuitState
                    || phase.source_role != SystemInteractionScoreSourceRole::Closure
                    || phase.entry_behavior
                        != SystemInteractionPhaseEntryBehavior::ContinuousTransfer
                    || phase.material_motion != "stored_charge_latches_and_quenches"
                    || phase.state_model_id.as_deref() != Some("raster_selection_cell_state")
                    || phase.start_ms != LATCH_START_MS
                    || phase.duration_ms != LATCH_DURATION_MS
                    || phase.noise_weight_milli != 0
                    || phase.render_functions != ["_release_latch_charge"]
            })
            || transition.is_none_or(|transition| {
                transition.from != "gray_cell_address"
                    || transition.to != "latch_charge_quench"
                    || transition.energy_relation
                        != SystemInteractionEnergyRelation::ContinuousTransfer
            })
        {
            return Err(SystemInteractionCandidatePipelineError::new(
                "score is not the frozen raster-logic root selection event",
            ));
        }

        let frame_count = usize::try_from(TOTAL_DURATION_MS.saturating_mul(48)).map_err(|_| {
            SystemInteractionCandidatePipelineError::new("raster-logic duration overflow")
        })?;
        let mut samples = vec![0.0_f64; frame_count];
        let mut circuit = SwitchedSelectionCell::default();
        clock_gray_cell_charge(&mut samples, &mut circuit);
        release_latch_charge(&mut samples, &mut circuit);
        condition_active_region(&mut samples, TARGET_PEAK);

        Ok(SystemInteractionScoreDrivenRenderV1 {
            engine_source_bytes: include_bytes!(
                "system_interaction_candidate_renderer_raster_logic_select.rs"
            )
            .to_vec(),
            phase_audits: vec![
                SystemInteractionEnginePhaseAuditV1 {
                    phase_id: "gray_cell_address".to_owned(),
                    render_functions: vec!["_clock_gray_cell_charge".to_owned()],
                    observed_noise_weight_milli: 0,
                },
                SystemInteractionEnginePhaseAuditV1 {
                    phase_id: "latch_charge_quench".to_owned(),
                    render_functions: vec!["_release_latch_charge".to_owned()],
                    observed_noise_weight_milli: 0,
                },
            ],
            wav_bytes: encode_pcm24_stereo(&samples),
        })
    }
}

#[derive(Debug, Default)]
struct SwitchedSelectionCell {
    cell_voltage: f64,
    latch_voltage: f64,
    branch_charge: [f64; 3],
    branch_current: [f64; 3],
    coupling_previous_input: f64,
    coupling_previous_output: f64,
}

fn clock_gray_cell_charge(samples: &mut [f64], circuit: &mut SwitchedSelectionCell) {
    let start = usize::try_from(ADDRESS_START_MS.saturating_mul(48)).expect("bounded start");
    let frames =
        usize::try_from(ADDRESS_DURATION_MS.saturating_mul(48)).expect("bounded address duration");
    let end = start.saturating_add(frames).min(samples.len());
    let time_step = 1.0 / (f64::from(SAMPLE_RATE_HZ) * OVERSAMPLE as f64);

    for sample in &mut samples[start..end] {
        let mut accumulated = 0.0_f64;
        for _ in 0..OVERSAMPLE {
            accumulated += 2.5 * step_switched_cell(circuit, true, false, time_step);
        }
        *sample = accumulated / OVERSAMPLE as f64;
    }
}

fn release_latch_charge(samples: &mut [f64], circuit: &mut SwitchedSelectionCell) {
    let start = usize::try_from(LATCH_START_MS.saturating_mul(48)).expect("bounded start");
    let frames =
        usize::try_from(LATCH_DURATION_MS.saturating_mul(48)).expect("bounded latch duration");
    let end = start.saturating_add(frames).min(samples.len());
    let time_step = 1.0 / (f64::from(SAMPLE_RATE_HZ) * OVERSAMPLE as f64);

    for sample in &mut samples[start..end] {
        let mut accumulated = 0.0_f64;
        for _ in 0..OVERSAMPLE {
            accumulated += step_switched_cell(circuit, false, true, time_step);
        }
        *sample = accumulated / OVERSAMPLE as f64;
    }
}

fn step_switched_cell(
    circuit: &mut SwitchedSelectionCell,
    address_connected: bool,
    latch_connected: bool,
    time_step: f64,
) -> f64 {
    let previous_cell = circuit.cell_voltage;
    let previous_latch = circuit.latch_voltage;
    let source_voltage = if address_connected { 1.0 } else { 0.0 };
    let address_rate = if address_connected { 1_650.0 } else { 340.0 };
    circuit.cell_voltage +=
        (source_voltage - circuit.cell_voltage) * (1.0 - (-address_rate * time_step).exp());

    let transfer_rate = if latch_connected { 1_080.0 } else { 0.0 };
    let transferred =
        (circuit.cell_voltage - circuit.latch_voltage) * (1.0 - (-transfer_rate * time_step).exp());
    circuit.cell_voltage -= 0.72 * transferred;
    circuit.latch_voltage += transferred;
    let latch_leak_rate = if latch_connected { 58.0 } else { 34.0 };
    circuit.latch_voltage *= (-latch_leak_rate * time_step).exp();

    let cell_current = (circuit.cell_voltage - previous_cell) / time_step;
    let latch_current = (circuit.latch_voltage - previous_latch) / time_step;
    let drive = if latch_connected {
        0.0008 * cell_current + 0.020 * latch_current
    } else {
        0.0028 * cell_current + 0.0041 * latch_current
    };
    let frequencies_hz = [910.0_f64, 1_537.0, 2_681.0];
    let damping = if latch_connected {
        [0.025_f64, 0.038, 0.065]
    } else {
        [0.047_f64, 0.061, 0.092]
    };
    let coupling = [0.74_f64, -0.42, 0.21];
    for branch in 0..frequencies_hz.len() {
        let omega = TAU * frequencies_hz[branch];
        let acceleration = coupling[branch] * drive
            - 2.0 * damping[branch] * omega * circuit.branch_current[branch]
            - omega.powi(2) * circuit.branch_charge[branch];
        circuit.branch_current[branch] += acceleration * time_step;
        circuit.branch_charge[branch] += circuit.branch_current[branch] * time_step;
    }

    let branch_radiation = 0.70 * circuit.branch_current[0] - 0.24 * circuit.branch_current[1]
        + 0.10 * circuit.branch_current[2];
    let raw_current = branch_radiation;
    // The output coupling capacitor removes static control voltage. It is part of this circuit,
    // not a post-render tone-shaping filter.
    let highpass_alpha = (-TAU * 285.0 * time_step).exp();
    let coupled = highpass_alpha
        * (circuit.coupling_previous_output + raw_current - circuit.coupling_previous_input);
    circuit.coupling_previous_input = raw_current;
    circuit.coupling_previous_output = coupled;
    coupled
}

fn condition_active_region(samples: &mut [f64], target_peak: f64) {
    let start = usize::try_from(ADDRESS_START_MS.saturating_mul(48)).expect("bounded start");
    let end_ms = LATCH_START_MS.saturating_add(LATCH_DURATION_MS);
    let end = usize::try_from(end_ms.saturating_mul(48))
        .expect("bounded end")
        .min(samples.len());
    let active = &mut samples[start..end];
    let mean = active.iter().sum::<f64>() / active.len().max(1) as f64;
    for sample in active.iter_mut() {
        *sample -= mean;
    }
    apply_boundary_fades(active, 48, 144);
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
