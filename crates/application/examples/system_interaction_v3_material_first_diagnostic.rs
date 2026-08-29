use std::{env, f64::consts::PI, fs, path::PathBuf};

use serde_json::json;
use timbre_application::render_system_interaction_v2;

const SAMPLE_RATE: u32 = 48_000;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory argument is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;
    let cases = [
        ("hover", "neutral_clear--balanced", "悬停提示"),
        ("select", "neutral_clear--balanced", "按下选择"),
        ("progress_tick", "neutral_clear--balanced", "进度步进"),
        ("toggle_on", "neutral_clear--balanced", "开关开启"),
        ("notification", "luxury_glass--balanced", "普通通知"),
    ];
    let mut items = Vec::new();
    for (index, (event_id, style_id, label_zh)) in cases.iter().enumerate() {
        let baseline = render_system_interaction_v2(event_id, style_id)?;
        let candidate = render_material_first(event_id)?;
        let baseline_name = format!("{:02}-{event_id}-A-tone-first.wav", index + 1);
        let candidate_name = format!("{:02}-{event_id}-B-material-first.wav", index + 1);
        fs::write(output.join(&baseline_name), &baseline.wav_bytes)?;
        fs::write(output.join(&candidate_name), &candidate)?;
        items.push(json!({
            "pair_id": format!("{event_id}-architecture"),
            "event_id": event_id,
            "label_zh": label_zh,
            "baseline_style_id": style_id,
            "variants": {
                "A": {"architecture":"tone_first_v2_baseline","relative_path":baseline_name},
                "B": {"architecture":"material_first_v3_diagnostic","relative_path":candidate_name}
            }
        }));
    }
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch23-system-interaction-material-first-diagnostic-v1",
        "purpose":"bounded_material_first_architecture_diagnostic",
        "renderer_version":"system-interaction-material-first-diagnostic-v1",
        "pair_count":5,
        "item_count":10,
        "items":items,
        "human_review_complete":false,
        "qualification_granted":false
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_material_first_diagnostic","output":output,"itemCount":10})
    );
    Ok(())
}

fn render_material_first(event_id: &str) -> Result<Vec<u8>, String> {
    let (duration_s, target_dbfs, salt) = match event_id {
        "hover" => (0.38, -14.0, 11),
        "select" => (0.48, -10.0, 23),
        "progress_tick" => (0.72, -10.5, 37),
        "toggle_on" => (0.68, -10.0, 53),
        "notification" => (0.82, -10.0, 71),
        _ => return Err("unsupported material-first diagnostic event".to_owned()),
    };
    let frames = (duration_s * f64::from(SAMPLE_RATE)).round() as usize;
    let mut mono = vec![0.0; frames];
    let mut fast_noise = 0.0;
    let mut slow_noise = 0.0;
    for (index, sample) in mono.iter_mut().enumerate() {
        let t = index as f64 / f64::from(SAMPLE_RATE);
        let white = deterministic_noise(index, salt);
        fast_noise += 0.22 * (white - fast_noise);
        slow_noise += 0.035 * (white - slow_noise);
        let band_noise = fast_noise - slow_noise;
        *sample = match event_id {
            "hover" => hover_material(t, band_noise, slow_noise),
            "select" => select_material(t, band_noise, slow_noise),
            "progress_tick" => progress_material(t, band_noise, slow_noise),
            "toggle_on" => toggle_material(t, band_noise, slow_noise),
            "notification" => notification_material(t, band_noise),
            _ => unreachable!(),
        };
    }
    remove_mean(&mut mono);
    let peak = mono.iter().map(|value| value.abs()).fold(0.0_f64, f64::max);
    if !peak.is_finite() || peak < 0.01 {
        return Err("material-first diagnostic produced silence".to_owned());
    }
    let gain = 10.0_f64.powf(target_dbfs / 20.0) / peak;
    let width = if event_id == "notification" {
        0.16
    } else {
        0.06
    };
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    let delay = 17_usize;
    for index in 0..frames {
        let dry = mono[index] * gain;
        let delayed = if index >= delay {
            mono[index - delay] * gain
        } else {
            0.0
        };
        left.push(dry + delayed * width);
        right.push(dry - delayed * width);
    }
    Ok(encode_pcm24_stereo_wav(&left, &right))
}

fn hover_material(t: f64, band_noise: f64, low_noise: f64) -> f64 {
    let x = t - 0.042;
    if !(0.0..0.16).contains(&x) {
        return 0.0;
    }
    let soft_attack = (x / 0.009).min(1.0).sin().powi(2);
    let air = band_noise * soft_attack * (-x / 0.034).exp() * 0.65;
    let touch = (2.0 * PI * 520.0 * x).sin() * (-x / 0.030).exp() * 0.10;
    let body = low_noise * (-x / 0.060).exp() * 0.12;
    air + touch + body
}

fn select_material(t: f64, band_noise: f64, low_noise: f64) -> f64 {
    let x = t - 0.050;
    if x < 0.0 {
        return 0.0;
    }
    let contact = band_noise * (-x / 0.0045).exp() * 0.74;
    let body = ((2.0 * PI * 178.0 * x).sin() * 0.42 + (2.0 * PI * 296.0 * x + 0.35).sin() * 0.22)
        * (-x / 0.072).exp();
    let press = if x < 0.115 {
        low_noise * (PI * x / 0.115).sin().max(0.0) * 0.22
    } else {
        0.0
    };
    let release_x = x - 0.150;
    let release = if release_x >= 0.0 {
        band_noise * (-release_x / 0.006).exp() * 0.13
    } else {
        0.0
    };
    contact + body + press + release
}

fn progress_material(t: f64, band_noise: f64, low_noise: f64) -> f64 {
    let x = t - 0.060;
    if x < 0.0 {
        return 0.0;
    }
    let engage = band_noise * (-x / 0.009).exp() * 0.40;
    let travel = if x < 0.300 {
        let window = (PI * x / 0.300).sin().max(0.0);
        (0.28 * low_noise + 0.10 * band_noise) * window
            + 0.13 * (2.0 * PI * (155.0 + 55.0 * x) * x).sin() * window
    } else {
        0.0
    };
    let settle_x = x - 0.315;
    let settle = if settle_x >= 0.0 {
        band_noise * (-settle_x / 0.006).exp() * 0.52
            + 0.34 * (2.0 * PI * 205.0 * settle_x).sin() * (-settle_x / 0.085).exp()
    } else {
        0.0
    };
    engage + travel + settle
}

fn toggle_material(t: f64, band_noise: f64, low_noise: f64) -> f64 {
    let x = t - 0.050;
    if x < 0.0 {
        return 0.0;
    }
    let contact = band_noise * (-x / 0.005).exp() * 0.55;
    let travel = if x < 0.225 {
        let window = (PI * x / 0.225).sin().max(0.0);
        (0.22 * low_noise + 0.08 * band_noise) * window
            + 0.10 * (2.0 * PI * (145.0 + 95.0 * x) * x).sin() * window
    } else {
        0.0
    };
    let latch_x = x - 0.245;
    let latch = if latch_x >= 0.0 {
        band_noise * (-latch_x / 0.004).exp() * 0.70
            + ((2.0 * PI * 165.0 * latch_x).sin() * 0.36
                + (2.0 * PI * 272.0 * latch_x).sin() * 0.20)
                * (-latch_x / 0.080).exp()
    } else {
        0.0
    };
    contact + travel + latch
}

fn notification_material(t: f64, band_noise: f64) -> f64 {
    let first = damped_chime(t - 0.065, 360.0, 0.23, 0.48);
    let second = damped_chime(t - 0.255, 455.0, 0.30, 0.42);
    let soft_contact = if t >= 0.065 {
        band_noise * (-(t - 0.065) / 0.012).exp() * 0.08
    } else {
        0.0
    };
    first + second + soft_contact
}

fn damped_chime(x: f64, frequency: f64, decay: f64, amplitude: f64) -> f64 {
    if x < 0.0 {
        return 0.0;
    }
    let attack = (x / 0.009).min(1.0).sin().powi(2);
    attack
        * (-x / decay).exp()
        * amplitude
        * ((2.0 * PI * frequency * x).sin() + 0.16 * (2.0 * PI * frequency * 2.01 * x + 0.2).sin())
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

fn remove_mean(values: &mut [f64]) {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    for value in values {
        *value -= mean;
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
    for (&left_value, &right_value) in left.iter().zip(right) {
        for value in [left_value, right_value] {
            let integer = (value * 8_388_607.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            output.extend_from_slice(&integer.to_le_bytes()[..3]);
        }
    }
    output
}
