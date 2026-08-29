use std::{
    env,
    f64::consts::PI,
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;
use timbre_application::render_system_interaction_v2;

const SAMPLE_RATE: u32 = 48_000;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = env::args_os().skip(1);
    let source = arguments
        .next()
        .map(PathBuf::from)
        .ok_or("absolute canonical source directory is required")?;
    let output = arguments
        .next()
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !source.is_absolute() || !source.is_dir() {
        return Err("canonical source directory must be an existing absolute directory".into());
    }
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;

    let hover_a = render_system_interaction_v2("hover", "neutral_clear--balanced")?.wav_bytes;
    let hover_b = process_source(&source.join("click_002.wav"), 240, -15.0, 4_500.0)?;
    let select_a = render_system_interaction_v2("select", "neutral_clear--balanced")?.wav_bytes;
    let select_b = process_source(&source.join("select_002.wav"), 350, -11.0, 6_000.0)?;
    let progress_a = process_source(&source.join("tick_004.wav"), 250, -12.0, 6_000.0)?;
    let progress_b = process_source(&source.join("click_001.wav"), 250, -12.0, 4_000.0)?;
    let workflow_a = process_source(&source.join("scroll_002.wav"), 1_100, -11.0, 5_000.0)?;
    let workflow_b = process_source(&source.join("scroll_003.wav"), 1_100, -11.0, 5_000.0)?;

    let cases = [
        (
            "hover-hybrid",
            "hover",
            "悬停提示",
            "A",
            "tone_first_v2_baseline",
            "batch22:hover:neutral_clear",
            hover_a,
        ),
        (
            "hover-hybrid",
            "hover",
            "悬停提示",
            "B",
            "asset_backed_hybrid_v1",
            "kenney:Audio/click_002.ogg",
            hover_b,
        ),
        (
            "select-hybrid",
            "select",
            "按下选择",
            "A",
            "tone_first_v2_baseline",
            "batch22:select:neutral_clear",
            select_a,
        ),
        (
            "select-hybrid",
            "select",
            "按下选择",
            "B",
            "asset_backed_hybrid_v1",
            "kenney:Audio/select_002.ogg",
            select_b,
        ),
        (
            "progress-increment-source",
            "progress_increment",
            "进度增加一格",
            "A",
            "asset_backed_hybrid_v1",
            "kenney:Audio/tick_004.ogg",
            progress_a,
        ),
        (
            "progress-increment-source",
            "progress_increment",
            "进度增加一格",
            "B",
            "asset_backed_hybrid_v1",
            "kenney:Audio/click_001.ogg",
            progress_b,
        ),
        (
            "workflow-step-source",
            "workflow_step_advanced",
            "流程进入下一步骤",
            "A",
            "asset_backed_hybrid_v1",
            "kenney:Audio/scroll_002.ogg",
            workflow_a,
        ),
        (
            "workflow-step-source",
            "workflow_step_advanced",
            "流程进入下一步骤",
            "B",
            "asset_backed_hybrid_v1",
            "kenney:Audio/scroll_003.ogg",
            workflow_b,
        ),
    ];
    let mut items = Vec::with_capacity(cases.len());
    for (index, (pair_id, event_id, label_zh, side, architecture, source_identity, wav_bytes)) in
        cases.into_iter().enumerate()
    {
        let relative_path = format!("{:02}-{event_id}-{side}.wav", index + 1);
        fs::write(output.join(&relative_path), &wav_bytes)?;
        items.push(json!({
            "pair_id":pair_id,
            "event_id":event_id,
            "label_zh":label_zh,
            "side":side,
            "architecture":architecture,
            "source_identity":source_identity,
            "relative_path":relative_path,
        }));
    }
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch24-system-interaction-hybrid-asset-diagnostic-v1",
        "purpose":"bounded_hybrid_asset_backed_system_interaction_diagnostic",
        "renderer_version":"system-interaction-hybrid-asset-diagnostic-v1",
        "source_registry_version":"system-interaction-hybrid-source-registry-v1",
        "pair_count":4,
        "item_count":8,
        "items":items,
        "human_review_complete":false,
        "qualification_granted":false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_hybrid_asset_diagnostic","output":output,"itemCount":8,"qualificationGranted":false})
    );
    Ok(())
}

fn process_source(
    path: &Path,
    target_ms: u32,
    target_dbfs: f64,
    cutoff_hz: f64,
) -> Result<Vec<u8>, String> {
    let (source_left, source_right) = decode_pcm24_stereo_wav(path)?;
    let target_frames = (u64::from(target_ms) * u64::from(SAMPLE_RATE) / 1_000) as usize;
    let mut left = vec![0.0; target_frames];
    let mut right = vec![0.0; target_frames];
    let copy_frames = target_frames.min(source_left.len());
    left[..copy_frames].copy_from_slice(&source_left[..copy_frames]);
    right[..copy_frames].copy_from_slice(&source_right[..copy_frames]);
    apply_lowpass(&mut left, cutoff_hz);
    apply_lowpass(&mut right, cutoff_hz);
    remove_mean(&mut left);
    remove_mean(&mut right);
    let fade_frames = (SAMPLE_RATE as usize / 1_000).max(1);
    for index in 0..fade_frames.min(copy_frames) {
        let gain = (0.5 * PI * index as f64 / fade_frames as f64).sin().powi(2);
        left[index] *= gain;
        right[index] *= gain;
    }
    let peak = left
        .iter()
        .chain(&right)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !peak.is_finite() || peak <= 0.001 {
        return Err("hybrid source is silent or non-finite".to_owned());
    }
    let gain = 10.0_f64.powf(target_dbfs / 20.0) / peak;
    for value in left.iter_mut().chain(&mut right) {
        *value *= gain;
    }
    Ok(encode_pcm24_stereo_wav(&left, &right))
}

fn decode_pcm24_stereo_wav(path: &Path) -> Result<(Vec<f64>, Vec<f64>), String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    if bytes.len() < 12
        || &bytes[0..4] != b"RIFF"
        || &bytes[8..12] != b"WAVE"
        || u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| "bad RIFF size")?) as usize
            != bytes.len() - 8
    {
        return Err("canonical source WAV contract invalid".to_owned());
    }
    let mut offset = 12_usize;
    let mut format_seen = false;
    let mut data: Option<&[u8]> = None;
    while offset < bytes.len() {
        if offset + 8 > bytes.len() {
            return Err("canonical source WAV chunk header truncated".to_owned());
        }
        let kind = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes(
            bytes[offset + 4..offset + 8]
                .try_into()
                .map_err(|_| "bad chunk size")?,
        ) as usize;
        let start = offset + 8;
        let end = start
            .checked_add(size)
            .ok_or_else(|| "canonical source WAV chunk overflow".to_owned())?;
        if end > bytes.len() {
            return Err("canonical source WAV chunk truncated".to_owned());
        }
        if kind == b"fmt " {
            if format_seen || size < 16 {
                return Err("canonical source WAV fmt chunk invalid".to_owned());
            }
            format_seen = true;
            let chunk = &bytes[start..end];
            let format = u16::from_le_bytes(chunk[0..2].try_into().map_err(|_| "bad format")?);
            let extensible_pcm = format == 0xFFFE
                && size >= 40
                && u16::from_le_bytes(chunk[18..20].try_into().map_err(|_| "bad valid depth")?)
                    == 24
                && u32::from_le_bytes(chunk[24..28].try_into().map_err(|_| "bad PCM subtype")?)
                    == 1;
            if (format != 1 && !extensible_pcm)
                || u16::from_le_bytes(chunk[2..4].try_into().map_err(|_| "bad channels")?) != 2
                || u32::from_le_bytes(chunk[4..8].try_into().map_err(|_| "bad rate")?)
                    != SAMPLE_RATE
                || u32::from_le_bytes(chunk[8..12].try_into().map_err(|_| "bad byte rate")?)
                    != SAMPLE_RATE * 6
                || u16::from_le_bytes(chunk[12..14].try_into().map_err(|_| "bad alignment")?) != 6
                || u16::from_le_bytes(chunk[14..16].try_into().map_err(|_| "bad depth")?) != 24
            {
                return Err("canonical source WAV PCM24 format invalid".to_owned());
            }
        } else if kind == b"data" {
            if data.is_some() || size % 6 != 0 {
                return Err("canonical source WAV data chunk invalid".to_owned());
            }
            data = Some(&bytes[start..end]);
        }
        offset = end + (size & 1);
    }
    if !format_seen || data.is_none() || offset != bytes.len() {
        return Err("canonical source WAV closure invalid".to_owned());
    }
    let data = data.expect("checked");
    let mut left = Vec::with_capacity(data.len() / 6);
    let mut right = Vec::with_capacity(data.len() / 6);
    for frame in data.chunks_exact(6) {
        left.push(decode_pcm24(&frame[0..3]));
        right.push(decode_pcm24(&frame[3..6]));
    }
    Ok((left, right))
}

fn decode_pcm24(bytes: &[u8]) -> f64 {
    let sign = if bytes[2] & 0x80 == 0 { 0 } else { 0xFF };
    let integer = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], sign]);
    f64::from(integer) / 8_388_608.0
}

fn apply_lowpass(values: &mut [f64], cutoff_hz: f64) {
    let alpha = 1.0 - (-2.0 * PI * cutoff_hz / f64::from(SAMPLE_RATE)).exp();
    let mut state = 0.0;
    for value in values {
        state += alpha * (*value - state);
        *value = state;
    }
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
