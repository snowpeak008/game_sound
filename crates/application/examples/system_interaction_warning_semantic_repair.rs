use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "warning-semantic-anchor-dsp-v1";

#[derive(Clone, Copy)]
struct Pulse {
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    end_hz: f64,
    amplitude: f64,
    companion_ratio: f64,
    companion_gain: f64,
}

struct Candidate {
    candidate_id: &'static str,
    architecture: &'static str,
    target_ms: usize,
    pulses: &'static [Pulse],
}

const RAPID_TRIPLE: [Pulse; 3] = [
    Pulse {
        start_ms: 35,
        duration_ms: 92,
        start_hz: 880.0,
        end_hz: 850.0,
        amplitude: 0.90,
        companion_ratio: 2.0,
        companion_gain: 0.08,
    },
    Pulse {
        start_ms: 175,
        duration_ms: 92,
        start_hz: 880.0,
        end_hz: 850.0,
        amplitude: 0.94,
        companion_ratio: 2.0,
        companion_gain: 0.08,
    },
    Pulse {
        start_ms: 315,
        duration_ms: 150,
        start_hz: 783.99,
        end_hz: 698.46,
        amplitude: 1.00,
        companion_ratio: 2.0,
        companion_gain: 0.10,
    },
];

const ALTERNATING_ALARM: [Pulse; 5] = [
    Pulse {
        start_ms: 30,
        duration_ms: 72,
        start_hz: 932.33,
        end_hz: 880.0,
        amplitude: 0.82,
        companion_ratio: 1.5,
        companion_gain: 0.07,
    },
    Pulse {
        start_ms: 135,
        duration_ms: 72,
        start_hz: 698.46,
        end_hz: 659.25,
        amplitude: 0.86,
        companion_ratio: 1.5,
        companion_gain: 0.07,
    },
    Pulse {
        start_ms: 270,
        duration_ms: 72,
        start_hz: 932.33,
        end_hz: 880.0,
        amplitude: 0.88,
        companion_ratio: 1.5,
        companion_gain: 0.07,
    },
    Pulse {
        start_ms: 375,
        duration_ms: 72,
        start_hz: 698.46,
        end_hz: 659.25,
        amplitude: 0.92,
        companion_ratio: 1.5,
        companion_gain: 0.07,
    },
    Pulse {
        start_ms: 525,
        duration_ms: 155,
        start_hz: 622.25,
        end_hz: 587.33,
        amplitude: 1.00,
        companion_ratio: 2.0,
        companion_gain: 0.08,
    },
];

const SHORT_SHORT_LONG: [Pulse; 3] = [
    Pulse {
        start_ms: 35,
        duration_ms: 82,
        start_hz: 830.61,
        end_hz: 830.61,
        amplitude: 0.86,
        companion_ratio: 4.0 / 3.0,
        companion_gain: 0.12,
    },
    Pulse {
        start_ms: 155,
        duration_ms: 82,
        start_hz: 830.61,
        end_hz: 830.61,
        amplitude: 0.92,
        companion_ratio: 4.0 / 3.0,
        companion_gain: 0.12,
    },
    Pulse {
        start_ms: 290,
        duration_ms: 235,
        start_hz: 739.99,
        end_hz: 622.25,
        amplitude: 1.00,
        companion_ratio: 4.0 / 3.0,
        companion_gain: 0.10,
    },
];

const CANDIDATES: [Candidate; 3] = [
    Candidate {
        candidate_id: "warning-candidate-a",
        architecture: "rapid_triple_attention_with_firm_stop",
        target_ms: 720,
        pulses: &RAPID_TRIPLE,
    },
    Candidate {
        candidate_id: "warning-candidate-b",
        architecture: "alternating_high_low_alarm_with_low_stop",
        target_ms: 820,
        pulses: &ALTERNATING_ALARM,
    },
    Candidate {
        candidate_id: "warning-candidate-c",
        architecture: "short_short_long_attention_rhythm",
        target_ms: 760,
        pulses: &SHORT_SHORT_LONG,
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
            "architecture": candidate.architecture,
            "relative_path": relative_path,
            "target_ms": candidate.target_ms,
            "expected_onset_count": candidate.pulses.len(),
            "onsets_ms": candidate.pulses.iter().map(|pulse| pulse.start_ms).collect::<Vec<_>>(),
        }));
    }
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch35-warning-semantic-anchor-repair-v1",
        "purpose": "single_bounded_neutral_warning_semantic_anchor_review",
        "renderer_version": RENDERER_VERSION,
        "generation_backend": "deterministic_rust_dsp",
        "model_generation_used": false,
        "external_asset_used": false,
        "candidate_count": 3,
        "items": items,
        "machine_scores_can_promote": false,
        "human_review_complete": false,
        "qualification_granted": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_warning_semantic_repair","output":output,"candidateCount":3,"qualificationGranted":false})
    );
    Ok(())
}

fn render(candidate: &Candidate) -> Vec<u8> {
    let frames = candidate.target_ms * SAMPLE_RATE as usize / 1_000;
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    for (pulse_index, pulse) in candidate.pulses.iter().enumerate() {
        let start = pulse.start_ms * SAMPLE_RATE as usize / 1_000;
        let length = pulse.duration_ms * SAMPLE_RATE as usize / 1_000;
        let mut phase = 0.0_f64;
        let mut companion_phase = 0.0_f64;
        for offset in 0..length {
            let position = offset as f64 / length.max(1) as f64;
            let frequency = pulse.start_hz + (pulse.end_hz - pulse.start_hz) * position;
            phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
            companion_phase += 2.0 * PI * frequency * pulse.companion_ratio / SAMPLE_RATE as f64;
            let attack = (position / 0.035).min(1.0);
            let release = ((1.0 - position) / 0.24).clamp(0.0, 1.0);
            let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (0.5 - 0.5 * (PI * release).cos());
            let urgency_tremolo = 0.93 + 0.07 * (2.0 * PI * 13.0 * position).sin();
            let tone = pulse.amplitude
                * envelope
                * urgency_tremolo
                * (phase.sin() + pulse.companion_gain * companion_phase.sin());
            let pan: f64 = if pulse_index % 2 == 0 { -0.035 } else { 0.035 };
            left[start + offset] += tone * ((1.0 - pan) * 0.5).sqrt();
            right[start + offset] += tone * ((1.0 + pan) * 0.5).sqrt();
        }
    }
    remove_mean(&mut left);
    remove_mean(&mut right);
    normalize_peak(&mut left, &mut right, -9.0);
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
    let data_size = (left.len() * 2 * 3) as u32;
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
