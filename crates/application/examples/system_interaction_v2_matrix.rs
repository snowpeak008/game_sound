use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    render_system_interaction_v2, system_interaction_v2_event_ids, system_interaction_v2_style_ids,
    validate_system_interaction_v2_registries,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory argument is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    validate_system_interaction_v2_registries()?;
    let events = system_interaction_v2_event_ids()?;
    let styles = system_interaction_v2_style_ids()?;
    fs::create_dir_all(output.join("audio"))?;
    let mut items = Vec::with_capacity(events.len() * styles.len());
    for event_id in &events {
        for style_id in &styles {
            let rendered = render_system_interaction_v2(event_id, style_id)?;
            let relative_path = format!("audio/{event_id}--{style_id}.wav");
            fs::write(output.join(&relative_path), &rendered.wav_bytes)?;
            items.push(json!({
                "event_id": rendered.event_id,
                "style_id": rendered.style_id,
                "label_zh": rendered.label_zh,
                "target_peak_dbfs": rendered.target_peak_dbfs,
                "expected_onset_count": rendered.expected_onset_count,
                "direction": rendered.direction,
                "style_fingerprint": rendered.style_fingerprint,
                "relative_path": relative_path,
                "frames": rendered.frames,
            }));
        }
    }
    let index = json!({
        "schema_version": "1.0.0",
        "renderer_version": "system-interaction-renderer-v2",
        "event_count": events.len(),
        "style_count": styles.len(),
        "expected_item_count": 224,
        "items": items,
        "qualification_granted": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_unqualified_v2_matrix","output":output,"itemCount":224})
    );
    Ok(())
}
