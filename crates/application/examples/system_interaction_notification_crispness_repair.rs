use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;

const SAMPLE_RATE: u32 = 48_000;
const RENDERER_VERSION: &str = "notification-crisp-dsp-v1";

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
        return Err("baseline must be an existing absolute WAV".into());
    }
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;
    fs::copy(&baseline, output.join("01-notification-A.wav"))?;
    fs::write(output.join("02-notification-B.wav"), render_candidate())?;
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch29-notification-crispness-repair-v1",
        "purpose":"single_bounded_notification_crispness_review",
        "renderer_version":RENDERER_VERSION,
        "generation_backend":"deterministic_rust_dsp",
        "model_generation_used":false,
        "external_asset_used":false,
        "pair_count":1,
        "item_count":2,
        "items":[
            {"side":"A","event_id":"notification","architecture":"batch28_production_revalidation_blocked_baseline","source_identity":baseline.file_name().and_then(|name| name.to_str()).unwrap_or("baseline"),"relative_path":"01-notification-A.wav"},
            {"side":"B","event_id":"notification","architecture":"immediate_short_single_tonal_gesture_v1","source_identity":format!("{RENDERER_VERSION}:notification"),"relative_path":"02-notification-B.wav"}
        ],
        "human_review_complete":false,
        "qualification_granted":false
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_notification_crispness_repair","output":output,"itemCount":2,"qualificationGranted":false})
    );
    Ok(())
}

fn render_candidate() -> Vec<u8> {
    let frames = 280 * SAMPLE_RATE as usize / 1_000;
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    let start = 14 * SAMPLE_RATE as usize / 1_000;
    let length = 150 * SAMPLE_RATE as usize / 1_000;
    let mut phase = 0.0_f64;
    for offset in 0..length {
        let position = offset as f64 / length as f64;
        let frequency = 587.33 + (659.25 - 587.33) * position;
        phase += 2.0 * PI * frequency / SAMPLE_RATE as f64;
        let attack = (position / 0.025).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-5.0 * position).exp();
        let tone = envelope * (phase.sin() + 0.055 * (2.0 * phase + 0.19).sin());
        left[start + offset] = tone;
        right[start + offset] = tone * 0.985;
    }
    remove_mean(&mut left);
    remove_mean(&mut right);
    normalize_peak(&mut left, &mut right, -9.5);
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
    let bytes = quantized.to_le_bytes();
    output.extend_from_slice(&bytes[..3]);
}
