use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "select-designed-earcon-dsp-v1";

struct Candidate {
    id: &'static str,
    architecture: &'static str,
    source_layer_topology: &'static str,
    pitch_topology: &'static str,
    envelope_topology: &'static str,
    ending_behavior: &'static str,
    target_ms: usize,
}

const CANDIDATES: [Candidate; 3] = [
    Candidate {
        id: "select-candidate-a",
        architecture: "rounded_upward_focus",
        source_layer_topology: "single_phase_continuous_carrier_with_quiet_octave_bloom",
        pitch_topology: "narrow_upward_focus_glide",
        envelope_topology: "slow_soft_attack_single_rounded_lobe",
        ending_behavior: "short_dry_dissolve",
        target_ms: 260,
    },
    Candidate {
        id: "select-candidate-b",
        architecture: "converging_soft_focus",
        source_layer_topology: "two_phase_continuous_carriers_converging_to_unison",
        pitch_topology: "opposed_inward_glides",
        envelope_topology: "overlapped_asymmetric_focus_window",
        ending_behavior: "unison_focus_then_soft_stop",
        target_ms: 300,
    },
    Candidate {
        id: "select-candidate-c",
        architecture: "pressed_release_curve",
        source_layer_topology: "single_folded_triangle_carrier_with_subtle_airless_shimmer",
        pitch_topology: "short_downward_press_then_partial_return",
        envelope_topology: "soft_press_hold_release_contour",
        ending_behavior: "gentle_return_without_second_onset",
        target_ms: 320,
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
    let mut items = Vec::new();
    for (index, candidate) in CANDIDATES.iter().enumerate() {
        let relative_path = format!("{:02}-{}.wav", index + 1, candidate.id);
        fs::write(
            output.join(&relative_path),
            render(index, candidate.target_ms),
        )?;
        items.push(json!({
            "candidate_id": candidate.id,
            "architecture": candidate.architecture,
            "architecture_signature": {
                "source_layer_topology": candidate.source_layer_topology,
                "pitch_topology": candidate.pitch_topology,
                "envelope_topology": candidate.envelope_topology,
                "ending_behavior": candidate.ending_behavior,
            },
            "semantic_event_grammar": "one_lightweight_selection_focus_action",
            "relative_path": relative_path,
            "target_ms": candidate.target_ms,
        }));
    }
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch39-select-designed-earcon-reopening-v1",
        "purpose":"single_bounded_select_designed_earcon_review",
        "renderer_version":RENDERER_VERSION,
        "generation_backend":"deterministic_rust_dsp",
        "model_generation_used":false,
        "python_renderer_used":false,
        "cuda_used":false,
        "external_asset_used":false,
        "retired_architectures":["broadband_contact_plus_modal_body","generic_click_plus_body","material_foley_hybrid"],
        "candidate_count":3,
        "items":items,
        "machine_scores_can_promote":false,
        "human_review_complete":false,
        "qualification_granted":false
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_select_designed_earcons","output":output,"candidateCount":3,"qualificationGranted":false})
    );
    Ok(())
}

fn render(index: usize, target_ms: usize) -> Vec<u8> {
    let frames = target_ms * SAMPLE_RATE as usize / 1_000;
    let mut mono = vec![0.0_f64; frames];
    match index {
        0 => render_rounded_upward(&mut mono),
        1 => render_converging(&mut mono),
        2 => render_pressed_release(&mut mono),
        _ => unreachable!(),
    }
    remove_mean(&mut mono);
    normalize_peak(&mut mono, -11.0);
    apply_edge_fade(&mut mono, 3);
    encode_pcm24_stereo_wav(&mono)
}

fn render_rounded_upward(samples: &mut [f64]) {
    let start = ms(22);
    let length = ms(155);
    let mut phase = 0.0;
    let mut octave_phase = 0.0;
    for offset in 0..length {
        let p = offset as f64 / length as f64;
        let smooth = p * p * (3.0 - 2.0 * p);
        let hz = 505.0 + 92.0 * smooth;
        phase += 2.0 * PI * hz / SAMPLE_RATE as f64;
        octave_phase += 2.0 * PI * hz * 2.0 / SAMPLE_RATE as f64;
        let env = soft_window(p, 0.20, 0.42).powf(1.15);
        samples[start + offset] += env * (phase.sin() + 0.055 * octave_phase.sin());
    }
}

fn render_converging(samples: &mut [f64]) {
    let start = ms(28);
    let length = ms(185);
    let mut low_phase = 0.0;
    let mut high_phase = 0.0;
    for offset in 0..length {
        let p = offset as f64 / length as f64;
        let focus = 1.0 - (1.0 - p).powi(3);
        let low_hz = 430.0 + 82.0 * focus;
        let high_hz = 650.0 - 138.0 * focus;
        low_phase += 2.0 * PI * low_hz / SAMPLE_RATE as f64;
        high_phase += 2.0 * PI * high_hz / SAMPLE_RATE as f64;
        let env = soft_window(p, 0.26, 0.30);
        let balance = 0.36 + 0.20 * focus;
        samples[start + offset] += env * (0.64 * low_phase.sin() + balance * high_phase.sin());
    }
}

fn render_pressed_release(samples: &mut [f64]) {
    let start = ms(20);
    let length = ms(220);
    let mut phase = 0.0;
    let mut shimmer_phase = 0.0;
    for offset in 0..length {
        let p = offset as f64 / length as f64;
        let contour = if p < 0.42 {
            p / 0.42
        } else {
            1.0 - 0.62 * ((p - 0.42) / 0.58)
        };
        let hz = 570.0 - 86.0 * contour;
        phase += 2.0 * PI * hz / SAMPLE_RATE as f64;
        shimmer_phase += 2.0 * PI * hz * 1.503 / SAMPLE_RATE as f64;
        let sine = phase.sin();
        let folded = (1.45 * sine).tanh() / 1.45_f64.tanh();
        let env = soft_window(p, 0.18, 0.34) * (0.88 + 0.12 * (PI * p).sin());
        samples[start + offset] += env * (0.94 * folded + 0.035 * shimmer_phase.sin());
    }
}

fn ms(value: usize) -> usize {
    value * SAMPLE_RATE as usize / 1_000
}

fn soft_window(position: f64, attack_fraction: f64, release_fraction: f64) -> f64 {
    let attack = (position / attack_fraction).clamp(0.0, 1.0);
    let release = ((1.0 - position) / release_fraction).clamp(0.0, 1.0);
    (0.5 - 0.5 * (PI * attack).cos()) * (0.5 - 0.5 * (PI * release).cos())
}

fn remove_mean(samples: &mut [f64]) {
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    for value in samples {
        *value -= mean;
    }
}

fn normalize_peak(samples: &mut [f64], target_dbfs: f64) {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(target_dbfs / 20.0) / peak;
    for value in samples {
        *value *= gain;
    }
}

fn apply_edge_fade(samples: &mut [f64], duration_ms: usize) {
    let frames = ms(duration_ms).min(samples.len() / 2);
    for index in 0..frames {
        let gain = 0.5 - 0.5 * (PI * index as f64 / frames.max(1) as f64).cos();
        samples[index] *= gain;
        let tail = samples.len() - 1 - index;
        samples[tail] *= gain;
    }
}

fn encode_pcm24_stereo_wav(samples: &[f64]) -> Vec<u8> {
    let data_size = (samples.len() * 6) as u32;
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
    for &sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
        let bytes = value.to_le_bytes();
        output.extend_from_slice(&bytes[..3]);
        output.extend_from_slice(&bytes[..3]);
    }
    output
}
