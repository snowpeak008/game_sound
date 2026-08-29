use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "warning-semantic-architecture-redesign-dsp-v1";

#[derive(Clone, Copy)]
enum Architecture {
    AlternatingDissonantPairs,
    RisingTensionDoubleBurst,
    InterruptedRoughSirenArcs,
}

struct Candidate {
    candidate_id: &'static str,
    architecture_family: &'static str,
    target_ms: usize,
    architecture: Architecture,
    event_grouping: &'static str,
    onset_count: usize,
    source_layer_topology: &'static str,
    pitch_contour_topology: &'static str,
    envelope_topology: &'static str,
    closure_behavior: &'static str,
}

const CANDIDATES: [Candidate; 3] = [
    Candidate {
        candidate_id: "warning-redesign-a",
        architecture_family: "alternating_dissonant_alarm_pairs",
        target_ms: 940,
        architecture: Architecture::AlternatingDissonantPairs,
        event_grouping: "three_high_low_pairs",
        onset_count: 6,
        source_layer_topology: "dissonant_dyad_gated_pulses",
        pitch_contour_topology: "high_low_alternation_repeated_three_times",
        envelope_topology: "six_hard_attack_short_gates",
        closure_behavior: "final_low_alarm_gate_without_new_motif",
    },
    Candidate {
        candidate_id: "warning-redesign-b",
        architecture_family: "rising_tension_double_burst",
        target_ms: 1_020,
        architecture: Architecture::RisingTensionDoubleBurst,
        event_grouping: "two_rising_triplet_bursts",
        onset_count: 6,
        source_layer_topology: "noise_transient_plus_tonal_dyad_body",
        pitch_contour_topology: "ascending_triplet_repeated_with_higher_energy",
        envelope_topology: "transient_led_triplet_gates",
        closure_behavior: "unresolved_high_gate_hard_stop",
    },
    Candidate {
        candidate_id: "warning-redesign-c",
        architecture_family: "interrupted_rough_siren_arcs",
        target_ms: 1_220,
        architecture: Architecture::InterruptedRoughSirenArcs,
        event_grouping: "two_sustained_arcs_with_silence_gap",
        onset_count: 2,
        source_layer_topology: "detuned_rough_pair_plus_subtle_noise",
        pitch_contour_topology: "rise_fall_arc_repeated_higher",
        envelope_topology: "two_sustained_tremolo_swells",
        closure_behavior: "second_arc_abrupt_cut",
    },
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;

    let mut items = Vec::with_capacity(CANDIDATES.len());
    for (index, candidate) in CANDIDATES.iter().enumerate() {
        let relative_path = format!("{:02}-{}.wav", index + 1, candidate.candidate_id);
        fs::write(output.join(&relative_path), render(candidate))?;
        items.push(json!({
            "candidate_id": candidate.candidate_id,
            "architecture_family": candidate.architecture_family,
            "relative_path": relative_path,
            "target_ms": candidate.target_ms,
            "architecture_signature": {
                "event_grouping": candidate.event_grouping,
                "onset_count": candidate.onset_count,
                "source_layer_topology": candidate.source_layer_topology,
                "pitch_contour_topology": candidate.pitch_contour_topology,
                "envelope_topology": candidate.envelope_topology,
                "closure_behavior": candidate.closure_behavior,
            },
            "changed_dimensions_from_failed_batch36": [
                "event_grouping",
                "onset_count",
                "source_layer_topology",
                "pitch_contour_topology",
                "envelope_topology",
                "closure_behavior"
            ],
        }));
    }
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch37-warning-semantic-architecture-redesign-v1",
        "purpose": "warning_architecture_redesign_before_any_new_human_review",
        "renderer_version": RENDERER_VERSION,
        "generation_backend": "deterministic_rust_dsp",
        "retired_renderer_version": "warning-anchor-timbre-polish-dsp-v1",
        "revoked_isolated_authority": "short_short_long_attention_rhythm",
        "model_generation_used": false,
        "external_asset_used": false,
        "candidate_count": 3,
        "items": items,
        "machine_scores_can_promote": false,
        "human_review_package_created": false,
        "qualification_granted": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_warning_architecture_redesign","output":output,"candidateCount":3,"qualificationGranted":false})
    );
    Ok(())
}

fn render(candidate: &Candidate) -> Vec<u8> {
    let frames = candidate.target_ms * SAMPLE_RATE as usize / 1_000;
    let mut mono = vec![0.0_f64; frames];
    match candidate.architecture {
        Architecture::AlternatingDissonantPairs => render_alternating_pairs(&mut mono),
        Architecture::RisingTensionDoubleBurst => render_rising_double_burst(&mut mono),
        Architecture::InterruptedRoughSirenArcs => render_interrupted_arcs(&mut mono),
    }
    remove_mean(&mut mono);
    normalize_peak(&mut mono, -10.0);
    apply_edge_fade(&mut mono, 2);
    encode_pcm24_stereo_wav(&mono)
}

fn render_alternating_pairs(samples: &mut [f64]) {
    let onsets = [30, 150, 300, 420, 570, 690];
    let durations = [86, 104, 86, 104, 86, 135];
    let bases = [820.0, 610.0, 820.0, 610.0, 820.0, 585.0];
    for index in 0..onsets.len() {
        add_gated_dyad(
            samples,
            onsets[index],
            durations[index],
            bases[index],
            bases[index] * 16.0 / 15.0,
            0.75 + index as f64 * 0.04,
            0.0,
        );
    }
}

fn render_rising_double_burst(samples: &mut [f64]) {
    let onsets = [40, 132, 224, 515, 607, 699];
    let bases = [500.0, 640.0, 805.0, 530.0, 680.0, 855.0];
    for index in 0..onsets.len() {
        add_noise_transient(
            samples,
            onsets[index],
            18,
            0.16 + index as f64 * 0.012,
            index as u32 + 71,
        );
        add_gated_dyad(
            samples,
            onsets[index],
            72 + (index % 3) * 10,
            bases[index],
            bases[index] * 45.0 / 32.0,
            0.68 + index as f64 * 0.045,
            38.0,
        );
    }
}

fn render_interrupted_arcs(samples: &mut [f64]) {
    add_rough_arc(samples, 45, 410, 510.0, 760.0, 535.0, 0.78, 101);
    add_rough_arc(samples, 625, 455, 560.0, 835.0, 585.0, 0.92, 211);
}

fn add_gated_dyad(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    first_hz: f64,
    second_hz: f64,
    amplitude: f64,
    downward_sweep_hz: f64,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut first_phase = 0.0;
    let mut second_phase = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length.max(1) as f64;
        let sweep = downward_sweep_hz * position;
        first_phase += 2.0 * PI * (first_hz - sweep) / SAMPLE_RATE as f64;
        second_phase += 2.0 * PI * (second_hz - sweep * 0.88) / SAMPLE_RATE as f64;
        let attack = (position / 0.055).min(1.0);
        let release = ((1.0 - position) / 0.22).clamp(0.0, 1.0);
        let envelope = attack * attack * release;
        samples[start + offset] +=
            amplitude * envelope * (0.68 * first_phase.sin() + 0.32 * second_phase.sin());
    }
}

fn add_noise_transient(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    amplitude: f64,
    mut state: u32,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut previous = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = (state as f64 / u32::MAX as f64) * 2.0 - 1.0;
        let high = white - previous * 0.82;
        previous = white;
        let position = offset as f64 / length.max(1) as f64;
        samples[start + offset] += amplitude * high * (1.0 - position).powi(3);
    }
}

#[allow(clippy::too_many_arguments)]
fn add_rough_arc(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    apex_hz: f64,
    end_hz: f64,
    amplitude: f64,
    mut state: u32,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut primary_phase = 0.0;
    let mut detuned_phase = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length.max(1) as f64;
        let frequency = if position < 0.5 {
            start_hz + (apex_hz - start_hz) * position * 2.0
        } else {
            apex_hz + (end_hz - apex_hz) * (position - 0.5) * 2.0
        };
        primary_phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
        detuned_phase += 2.0 * PI * frequency * 1.038 / SAMPLE_RATE as f64;
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (state as f64 / u32::MAX as f64) * 2.0 - 1.0;
        let attack = (position / 0.08).min(1.0);
        let release = if position < 0.92 {
            1.0
        } else {
            ((1.0 - position) / 0.08).clamp(0.0, 1.0)
        };
        let tremolo = 0.72 + 0.28 * (2.0 * PI * 10.5 * position).sin().abs();
        samples[start + offset] += amplitude
            * attack
            * release
            * tremolo
            * (0.62 * primary_phase.sin() + 0.30 * detuned_phase.sin() + 0.035 * noise);
    }
}

fn remove_mean(samples: &mut [f64]) {
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    for sample in samples {
        *sample -= mean;
    }
}

fn normalize_peak(samples: &mut [f64], target_dbfs: f64) {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(target_dbfs / 20.0) / peak;
    for sample in samples {
        *sample *= gain;
    }
}

fn apply_edge_fade(samples: &mut [f64], duration_ms: usize) {
    let length = (duration_ms * SAMPLE_RATE as usize / 1_000).min(samples.len() / 2);
    for index in 0..length {
        let gain = 0.5 - 0.5 * (PI * index as f64 / length.max(1) as f64).cos();
        samples[index] *= gain;
        let tail = samples.len() - 1 - index;
        samples[tail] *= gain;
    }
}

fn encode_pcm24_stereo_wav(mono: &[f64]) -> Vec<u8> {
    let data_size = (mono.len() * 6) as u32;
    let mut output = Vec::with_capacity(44 + data_size as usize);
    output.extend_from_slice(b"RIFF");
    output.extend_from_slice(&(36 + data_size).to_le_bytes());
    output.extend_from_slice(b"WAVEfmt ");
    output.extend_from_slice(&16_u32.to_le_bytes());
    output.extend_from_slice(&1_u16.to_le_bytes());
    output.extend_from_slice(&2_u16.to_le_bytes());
    output.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    output.extend_from_slice(&(SAMPLE_RATE * 6).to_le_bytes());
    output.extend_from_slice(&6_u16.to_le_bytes());
    output.extend_from_slice(&24_u16.to_le_bytes());
    output.extend_from_slice(b"data");
    output.extend_from_slice(&data_size.to_le_bytes());
    for &sample in mono {
        push_pcm24(&mut output, sample * 0.7071067811865476);
        push_pcm24(&mut output, sample * 0.7071067811865476);
    }
    output
}

fn push_pcm24(output: &mut Vec<u8>, sample: f64) {
    let quantized = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
    output.extend_from_slice(&quantized.to_le_bytes()[..3]);
}
