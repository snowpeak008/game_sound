use std::{
    env,
    f64::consts::PI,
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "system-interaction-non-regression-dsp-v3";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args_os().skip(1);
    let baseline = absolute_existing_directory(arguments.next(), "baseline directory")?;
    let output = arguments
        .next()
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;

    let cases = [
        (
            "hover-non-regression",
            "hover",
            "悬停提示",
            "01-hover-A.wav",
            baseline.join("01-hover-A.wav"),
            render_event("hover")?,
        ),
        (
            "select-non-regression",
            "select",
            "按下选择",
            "03-select-A.wav",
            baseline.join("03-select-A.wav"),
            render_event("select")?,
        ),
        (
            "progress-increment-non-regression",
            "progress_increment",
            "进度增加一格",
            "05-progress_increment-A.wav",
            baseline.join("05-progress_increment-A.wav"),
            render_event("progress_increment")?,
        ),
        (
            "workflow-step-non-regression",
            "workflow_step_advanced",
            "流程进入下一步骤",
            "07-workflow_step_advanced-A.wav",
            baseline.join("07-workflow_step_advanced-A.wav"),
            render_event("workflow_step_advanced")?,
        ),
    ];
    let mut items = Vec::with_capacity(8);
    for (ordinal, (pair_id, event_id, label_zh, baseline_name, baseline_path, candidate)) in
        cases.into_iter().enumerate()
    {
        if !baseline_path.is_file() {
            return Err(format!("baseline missing: {}", baseline_path.display()).into());
        }
        let a_name = format!("{:02}-{event_id}-A.wav", ordinal * 2 + 1);
        let b_name = format!("{:02}-{event_id}-B.wav", ordinal * 2 + 2);
        fs::copy(&baseline_path, output.join(&a_name))?;
        fs::write(output.join(&b_name), candidate)?;
        items.push(json!({
            "pair_id":pair_id,"event_id":event_id,"label_zh":label_zh,"side":"A",
            "architecture":"frozen_batch24_baseline","source_identity":baseline_name,
            "relative_path":a_name,
        }));
        items.push(json!({
            "pair_id":pair_id,"event_id":event_id,"label_zh":label_zh,"side":"B",
            "architecture":"deterministic_rust_dsp_non_regression_v1","source_identity":format!("{RENDERER_VERSION}:{event_id}"),
            "relative_path":b_name,
        }));
    }
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch25-system-interaction-non-regression-v1",
        "purpose":"single_bounded_system_interaction_non_regression_review",
        "renderer_version":RENDERER_VERSION,
        "generation_backend":"deterministic_rust_dsp",
        "model_generation_used":false,
        "external_asset_used":false,
        "pair_count":4,"item_count":8,"items":items,
        "human_review_complete":false,"qualification_granted":false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_non_regression_diagnostic","output":output,"itemCount":8,"qualificationGranted":false})
    );
    Ok(())
}

fn absolute_existing_directory(
    value: Option<std::ffi::OsString>,
    label: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let path = value
        .map(PathBuf::from)
        .ok_or_else(|| format!("absolute {label} is required"))?;
    if !path.is_absolute() || !path.is_dir() {
        return Err(format!("{label} must be an existing absolute directory").into());
    }
    Ok(path)
}

fn render_event(event_id: &str) -> Result<Vec<u8>, String> {
    let (target_ms, target_peak_dbfs, target_active_rms_dbfs) = match event_id {
        "hover" => (180, -15.0, -23.5),
        "select" => (280, -10.0, -19.5),
        "progress_increment" => (360, -12.0, -21.0),
        "workflow_step_advanced" => (720, -11.0, -21.0),
        _ => return Err("unsupported non-regression event".to_owned()),
    };
    let frames = target_ms as usize * SAMPLE_RATE as usize / 1_000;
    let mut samples = vec![0.0; frames];
    match event_id {
        "hover" => {
            add_colored_contact(&mut samples, 22, 46, 900.0, 3_200.0, 0.56, 0xA17E_0201);
            add_sine_pulse(&mut samples, 28, 42, 285.0, 285.0, 0.045, 0.0);
            compress_crest(&mut samples, 2.4);
        }
        "select" => {
            add_colored_contact(&mut samples, 36, 32, 520.0, 2_200.0, 0.58, 0x5E1E_C801);
            add_sine_pulse(&mut samples, 42, 118, 175.0, 145.0, 0.36, 0.035);
        }
        "progress_increment" => {
            add_sine_pulse(&mut samples, 45, 95, 300.0, 385.0, 0.30, 0.04);
            add_colored_contact(&mut samples, 48, 32, 850.0, 2_800.0, 0.20, 0xB009_0101);
            add_sine_pulse(&mut samples, 168, 82, 455.0, 455.0, 0.24, 0.03);
        }
        "workflow_step_advanced" => {
            add_motion_texture(&mut samples, 82, 210, 280.0, 1_600.0, 0.38, 0xF10A_0301);
            add_colored_contact(&mut samples, 362, 42, 480.0, 1_800.0, 0.31, 0xF10A_0201);
            add_sine_pulse(&mut samples, 368, 128, 220.0, 185.0, 0.40, 0.035);
        }
        _ => unreachable!(),
    }
    remove_mean(&mut samples);
    normalize_active(&mut samples, target_active_rms_dbfs, target_peak_dbfs)?;
    apply_edge_fade(&mut samples, 2);
    Ok(encode_pcm24_stereo_wav(&samples))
}

#[allow(clippy::too_many_arguments)]
fn add_sine_pulse(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    end_hz: f64,
    amplitude: f64,
    harmonic: f64,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut phase = 0.0;
    for offset in 0..length {
        let position = offset as f64 / length.max(1) as f64;
        let frequency = start_hz + (end_hz - start_hz) * position;
        phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
        let attack = (position / 0.075).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-5.2 * position).exp();
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * (phase.sin() + harmonic * (2.0 * phase + 0.17).sin());
        }
    }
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
        let band = low_state - high_state;
        let position = offset as f64 / length.max(1) as f64;
        let attack = (position / 0.06).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-6.8 * position).exp();
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * band;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn add_motion_texture(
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
        let envelope = (PI * position).sin().powi(2);
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * (low_state - high_state);
        }
    }
}

fn compress_crest(samples: &mut [f64], drive: f64) {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return;
    }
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
    let initial_peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !initial_peak.is_finite() || initial_peak <= 0.001 {
        return Err("candidate is silent or non-finite".to_owned());
    }
    let threshold = initial_peak * 0.01;
    let active: Vec<f64> = samples
        .iter()
        .copied()
        .filter(|value| value.abs() >= threshold)
        .collect();
    if active.len() < SAMPLE_RATE as usize / 200 {
        return Err("candidate active window is too short".to_owned());
    }
    let rms = (active.iter().map(|value| value * value).sum::<f64>() / active.len() as f64).sqrt();
    let rms_gain = 10.0_f64.powf(target_rms_dbfs / 20.0) / rms;
    let peak_gain = 10.0_f64.powf(target_peak_dbfs / 20.0) / initial_peak;
    let gain = rms_gain.min(peak_gain);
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

#[allow(dead_code)]
fn _assert_path_safe(_path: &Path) {}
