use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "warning-anchor-timbre-polish-dsp-v1";
const ONSETS_MS: [usize; 3] = [35, 155, 290];
const DURATIONS_MS: [usize; 3] = [82, 82, 235];

struct Candidate {
    candidate_id: &'static str,
    architecture: &'static str,
    first_hz: f64,
    final_start_hz: f64,
    final_end_hz: f64,
    octave_body_gain: f64,
    harmonic_gain: f64,
    target_peak_dbfs: f64,
}

const CANDIDATES: [Candidate; 3] = [
    Candidate {
        candidate_id: "warning-timbre-a",
        architecture: "rounded_clear_octave_body",
        first_hz: 739.99,
        final_start_hz: 659.25,
        final_end_hz: 554.37,
        octave_body_gain: 0.16,
        harmonic_gain: 0.035,
        target_peak_dbfs: -10.0,
    },
    Candidate {
        candidate_id: "warning-timbre-b",
        architecture: "warm_lower_octave_body",
        first_hz: 698.46,
        final_start_hz: 622.25,
        final_end_hz: 523.25,
        octave_body_gain: 0.24,
        harmonic_gain: 0.020,
        target_peak_dbfs: -10.5,
    },
    Candidate {
        candidate_id: "warning-timbre-c",
        architecture: "restrained_light_clear",
        first_hz: 783.99,
        final_start_hz: 698.46,
        final_end_hz: 587.33,
        octave_body_gain: 0.12,
        harmonic_gain: 0.025,
        target_peak_dbfs: -10.5,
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
    let mut items = Vec::with_capacity(3);
    for (index, candidate) in CANDIDATES.iter().enumerate() {
        let relative_path = format!("{:02}-{}.wav", index + 1, candidate.candidate_id);
        fs::write(output.join(&relative_path), render(candidate))?;
        items.push(json!({
            "candidate_id": candidate.candidate_id,
            "architecture": candidate.architecture,
            "relative_path": relative_path,
            "target_ms": 760,
            "expected_onset_count": 3,
            "onsets_ms": ONSETS_MS,
            "durations_ms": DURATIONS_MS,
            "frozen_rhythm_grammar": "short_short_long_attention_rhythm",
            "source_semantic_anchor_audio_sha256": "cd631f86b56c73db4a124ad678eaf4946946434be331c5e12b922cebc07220ea",
        }));
    }
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch36-warning-anchor-timbre-polish-v1",
        "purpose":"single_bounded_warning_anchor_timbre_polish_review",
        "renderer_version":RENDERER_VERSION,
        "generation_backend":"deterministic_rust_dsp",
        "model_generation_used":false,
        "external_asset_used":false,
        "candidate_count":3,
        "items":items,
        "machine_scores_can_promote":false,
        "human_review_complete":false,
        "qualification_granted":false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_warning_timbre_polish","output":output,"candidateCount":3,"qualificationGranted":false})
    );
    Ok(())
}

fn render(candidate: &Candidate) -> Vec<u8> {
    let frames = 760 * SAMPLE_RATE as usize / 1_000;
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    for pulse_index in 0..3 {
        let start = ONSETS_MS[pulse_index] * SAMPLE_RATE as usize / 1_000;
        let length = DURATIONS_MS[pulse_index] * SAMPLE_RATE as usize / 1_000;
        let (start_hz, end_hz, amplitude) = if pulse_index < 2 {
            (
                candidate.first_hz,
                candidate.first_hz,
                0.88 + pulse_index as f64 * 0.06,
            )
        } else {
            (candidate.final_start_hz, candidate.final_end_hz, 1.0)
        };
        let mut phase = 0.0_f64;
        let mut octave_phase = 0.0_f64;
        let mut harmonic_phase = 0.0_f64;
        for offset in 0..length {
            let position = offset as f64 / length.max(1) as f64;
            let frequency = start_hz + (end_hz - start_hz) * position;
            phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
            octave_phase += 2.0 * PI * frequency * 0.5 / SAMPLE_RATE as f64;
            harmonic_phase += 2.0 * PI * frequency * 2.0 / SAMPLE_RATE as f64;
            let attack = (position / 0.09).min(1.0);
            let release = ((1.0 - position) / 0.36).clamp(0.0, 1.0);
            let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (0.5 - 0.5 * (PI * release).cos());
            let tone = amplitude
                * envelope
                * (phase.sin()
                    + candidate.octave_body_gain * octave_phase.sin()
                    + candidate.harmonic_gain * harmonic_phase.sin());
            let pan: f64 = if pulse_index % 2 == 0 { -0.018 } else { 0.018 };
            left[start + offset] += tone * ((1.0 - pan) * 0.5).sqrt();
            right[start + offset] += tone * ((1.0 + pan) * 0.5).sqrt();
        }
    }
    remove_mean(&mut left);
    remove_mean(&mut right);
    normalize_peak(&mut left, &mut right, candidate.target_peak_dbfs);
    apply_edge_fade(&mut left, 2);
    apply_edge_fade(&mut right, 2);
    encode_pcm24_stereo_wav(&left, &right)
}

fn remove_mean(samples: &mut [f64]) {
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    for sample in samples {
        *sample -= mean;
    }
}

fn normalize_peak(left: &mut [f64], right: &mut [f64], target_dbfs: f64) {
    let peak = left
        .iter()
        .chain(right.iter())
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(target_dbfs / 20.0) / peak;
    for sample in left.iter_mut().chain(right.iter_mut()) {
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

fn encode_pcm24_stereo_wav(left: &[f64], right: &[f64]) -> Vec<u8> {
    let data_size = (left.len() * 6) as u32;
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
    for (&left_sample, &right_sample) in left.iter().zip(right) {
        push_pcm24(&mut output, left_sample);
        push_pcm24(&mut output, right_sample);
    }
    output
}

fn push_pcm24(output: &mut Vec<u8>, sample: f64) {
    let quantized = (sample.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
    output.extend_from_slice(&quantized.to_le_bytes()[..3]);
}
