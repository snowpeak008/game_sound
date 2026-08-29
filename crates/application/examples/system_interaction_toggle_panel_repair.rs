use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "system-interaction-material-dsp-v1";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cases = [
        (
            "toggle_on",
            "开关开启",
            root.join("outputs/sfx-batch22/system-interaction-v2-final-review-v1/05-toggle_on.wav"),
        ),
        (
            "toggle_off",
            "开关关闭",
            root.join(
                "outputs/sfx-batch21/system-interaction-event-grammar-v1/review/04-toggle_off.wav",
            ),
        ),
        (
            "panel_open",
            "面板打开",
            root.join(
                "outputs/sfx-batch21/system-interaction-event-grammar-v1/review/05-panel_open.wav",
            ),
        ),
    ];
    let mut items = Vec::with_capacity(6);
    for (index, (event_id, label_zh, baseline)) in cases.into_iter().enumerate() {
        if !baseline.is_file() {
            return Err(format!("baseline missing for {event_id}").into());
        }
        let a_name = format!("{:02}-{event_id}-A.wav", index * 2 + 1);
        let b_name = format!("{:02}-{event_id}-B.wav", index * 2 + 2);
        fs::copy(&baseline, output.join(&a_name))?;
        fs::write(output.join(&b_name), render_event(event_id)?)?;
        items.push(json!({
            "pair_id": format!("{event_id}-material-repair"),
            "side": "A",
            "event_id": event_id,
            "label_zh": label_zh,
            "architecture": "frozen_low_comfort_baseline",
            "source_identity": baseline.file_name().and_then(|value| value.to_str()).unwrap_or("baseline"),
            "relative_path": a_name,
        }));
        items.push(json!({
            "pair_id": format!("{event_id}-material-repair"),
            "side": "B",
            "event_id": event_id,
            "label_zh": label_zh,
            "architecture": "deterministic_material_first_dsp_v1",
            "source_identity": format!("{RENDERER_VERSION}:{event_id}"),
            "relative_path": b_name,
        }));
    }
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch31-system-interaction-toggle-panel-repair-v1",
        "purpose": "single_bounded_toggle_panel_material_repair_review",
        "renderer_version": RENDERER_VERSION,
        "generation_backend": "deterministic_rust_dsp",
        "model_generation_used": false,
        "external_asset_used": false,
        "pair_count": 3,
        "item_count": 6,
        "items": items,
        "qualification_granted": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_toggle_panel_repair","output":output,"itemCount":6,"qualificationGranted":false})
    );
    Ok(())
}

fn render_event(event_id: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let (duration_ms, target_peak_dbfs) = match event_id {
        "toggle_on" | "toggle_off" => (420_usize, -9.5),
        "panel_open" => (620, -9.5),
        _ => return Err("unsupported event".into()),
    };
    let frames = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut mono = vec![0.0_f64; frames];
    match event_id {
        "toggle_on" => {
            add_contact(&mut mono, 22, 205.0, 0.58, 11);
            add_state_motion(&mut mono, 118, 82, 245.0, 345.0, 0.24, 23);
            add_contact(&mut mono, 128, 330.0, 0.76, 37);
        }
        "toggle_off" => {
            add_contact(&mut mono, 22, 325.0, 0.62, 43);
            add_state_motion(&mut mono, 118, 82, 340.0, 235.0, 0.22, 59);
            add_contact(&mut mono, 128, 190.0, 0.74, 71);
        }
        "panel_open" => {
            add_contact(&mut mono, 24, 185.0, 0.28, 83);
            add_panel_motion(&mut mono, 112, 230, 97);
            add_contact(&mut mono, 354, 285.0, 0.42, 109);
        }
        _ => unreachable!(),
    }
    remove_mean(&mut mono);
    normalize_peak(&mut mono, target_peak_dbfs);
    apply_edge_fade(&mut mono, 3);
    let mut left = mono.clone();
    let mut right = vec![0.0; frames];
    let delay = 7_usize;
    for index in 0..frames {
        let delayed = if index >= delay {
            mono[index - delay]
        } else {
            0.0
        };
        left[index] = 0.96 * mono[index] + 0.04 * delayed;
        right[index] = 0.94 * mono[index] + 0.06 * delayed;
    }
    let stereo_peak = left
        .iter()
        .chain(&right)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let target = 10.0_f64.powf(target_peak_dbfs / 20.0);
    let correction = target / stereo_peak;
    for value in left.iter_mut().chain(&mut right) {
        *value *= correction;
    }
    Ok(encode_pcm24_stereo_wav(&left, &right))
}

fn add_contact(samples: &mut [f64], start_ms: usize, body_hz: f64, amount: f64, salt: u32) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = 58 * SAMPLE_RATE as usize / 1_000;
    let mut smooth_noise = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let time = offset as f64 / SAMPLE_RATE as f64;
        let raw = deterministic_noise(start + offset, salt);
        smooth_noise += 0.07 * (raw - smooth_noise);
        let click = smooth_noise * (-time / 0.0085).exp();
        let body = (2.0 * PI * body_hz * time).sin() * (-time / 0.032).exp();
        let soft_edge = (time / 0.0018).min(1.0);
        samples[start + offset] += amount * soft_edge * (0.46 * click + 0.54 * body);
    }
}

fn add_state_motion(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    end_hz: f64,
    amount: f64,
    salt: u32,
) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut phase = 0.0;
    let mut smooth_noise = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length as f64;
        let frequency = start_hz + (end_hz - start_hz) * position;
        phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
        let window = (PI * position).sin().powi(2);
        let raw = deterministic_noise(start + offset, salt);
        smooth_noise += 0.10 * (raw - smooth_noise);
        samples[start + offset] += amount * window * (0.58 * phase.sin() + 0.18 * smooth_noise);
    }
}

fn add_panel_motion(samples: &mut [f64], start_ms: usize, duration_ms: usize, salt: u32) {
    let start = start_ms * SAMPLE_RATE as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE as usize / 1_000;
    let mut low_noise = 0.0;
    let mut phase = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length as f64;
        let raw = deterministic_noise(start + offset, salt);
        low_noise += (0.012 + 0.018 * position) * (raw - low_noise);
        phase += 2.0 * PI * (150.0 + 145.0 * position) / SAMPLE_RATE as f64;
        let window = (PI * position).sin().powf(0.75);
        let texture = low_noise * (0.74 - 0.28 * position);
        let direction = phase.sin() * 0.13;
        samples[start + offset] += 0.48 * window * (texture + direction);
    }
}

fn deterministic_noise(index: usize, salt: u32) -> f64 {
    let mut value = (index as u32 + 1)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(salt.wrapping_mul(0x85EB_CA77));
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    f64::from(value & 0xFFFF) / 32_767.5 - 1.0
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
