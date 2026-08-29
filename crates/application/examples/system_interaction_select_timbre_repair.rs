use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "select-family-matched-dsp-v1";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args_os().skip(1);
    let baseline = arguments
        .next()
        .map(PathBuf::from)
        .ok_or("absolute baseline WAV is required")?;
    let output = arguments
        .next()
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !baseline.is_absolute() || !baseline.is_file() {
        return Err("baseline must be an existing absolute file".into());
    }
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;
    fs::copy(&baseline, output.join("01-select-A.wav"))?;
    fs::write(output.join("02-select-B.wav"), render_select()?)?;
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch26-select-timbre-family-repair-v1",
        "purpose":"single_bounded_select_timbre_non_regression_review",
        "renderer_version":RENDERER_VERSION,
        "generation_backend":"deterministic_rust_dsp",
        "model_generation_used":false,
        "external_asset_used":false,
        "pair_count":1,"item_count":2,
        "items":[
            {"pair_id":"select-timbre-repair","event_id":"select","side":"A","architecture":"batch25_select_low_comfort_anchor","source_identity":"batch25:select:dsp-v3","relative_path":"01-select-A.wav"},
            {"pair_id":"select-timbre-repair","event_id":"select","side":"B","architecture":"family_matched_soft_press_v1","source_identity":format!("{RENDERER_VERSION}:select"),"relative_path":"02-select-B.wav"}
        ],
        "human_review_complete":false,"qualification_granted":false
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_select_timbre_repair","output":output,"itemCount":2,"qualificationGranted":false})
    );
    Ok(())
}

fn render_select() -> Result<Vec<u8>, String> {
    let frames = 240_usize * SAMPLE_RATE as usize / 1_000;
    let mut samples = vec![0.0; frames];
    add_colored_contact(&mut samples, 30, 50, 720.0, 2_800.0, 0.62, 0x5E1E_D101);
    add_soft_body(&mut samples, 38, 72, 215.0, 188.0, 0.095);
    compress_crest(&mut samples, 2.1);
    remove_mean(&mut samples);
    normalize_active(&mut samples, -20.5, -10.5)?;
    apply_edge_fade(&mut samples, 2);
    Ok(encode_pcm24_stereo_wav(&samples))
}

#[allow(clippy::too_many_arguments)]
fn add_colored_contact(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    low_hz: f64,
    high_hz: f64,
    amplitude: f64,
    mut state: u32,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let low_alpha = 1.0 - (-2.0 * PI * high_hz / SAMPLE_RATE as f64).exp();
    let high_alpha = 1.0 - (-2.0 * PI * low_hz / SAMPLE_RATE as f64).exp();
    let mut low_state = 0.0;
    let mut high_state = 0.0;
    for offset in 0..length {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let white = (state as f64 / u32::MAX as f64) * 2.0 - 1.0;
        low_state += low_alpha * (white - low_state);
        high_state += high_alpha * (low_state - high_state);
        let position = offset as f64 / length.max(1) as f64;
        let attack = (position / 0.085).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-5.9 * position).exp();
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * (low_state - high_state);
        }
    }
}

fn add_soft_body(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    end_hz: f64,
    amplitude: f64,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut phase = 0.0;
    for offset in 0..length {
        let position = offset as f64 / length.max(1) as f64;
        let frequency = start_hz + (end_hz - start_hz) * position;
        phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
        let attack = (position / 0.10).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-6.2 * position).exp();
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * phase.sin();
        }
    }
}

fn compress_crest(samples: &mut [f64], drive: f64) {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let normalizer = drive.tanh();
    for value in samples {
        *value = (drive * (*value / peak)).tanh() / normalizer;
    }
}

fn normalize_active(
    samples: &mut [f64],
    target_rms_dbfs: f64,
    target_peak_dbfs: f64,
) -> Result<(), String> {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !peak.is_finite() || peak <= 0.001 {
        return Err("select candidate is silent or non-finite".to_owned());
    }
    let active: Vec<f64> = samples
        .iter()
        .copied()
        .filter(|value| value.abs() >= peak * 0.01)
        .collect();
    if active.len() < SAMPLE_RATE as usize / 200 {
        return Err("select active window is too short".to_owned());
    }
    let rms = (active.iter().map(|value| value * value).sum::<f64>() / active.len() as f64).sqrt();
    let gain = (10.0_f64.powf(target_rms_dbfs / 20.0) / rms)
        .min(10.0_f64.powf(target_peak_dbfs / 20.0) / peak);
    for value in samples {
        *value *= gain;
    }
    Ok(())
}

fn remove_mean(samples: &mut [f64]) {
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    for value in samples {
        *value -= mean;
    }
}

fn apply_edge_fade(samples: &mut [f64], duration_ms: usize) {
    let frames = duration_ms * SAMPLE_RATE as usize / 1_000;
    for index in 0..frames.min(samples.len() / 2) {
        let gain = (0.5 * PI * index as f64 / frames.max(1) as f64)
            .sin()
            .powi(2);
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
        let integer = (sample * 8_388_607.0)
            .round()
            .clamp(-8_388_608.0, 8_388_607.0) as i32;
        let packed = integer.to_le_bytes();
        output.extend_from_slice(&packed[..3]);
        output.extend_from_slice(&packed[..3]);
    }
    output
}
