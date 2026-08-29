use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    render_system_interaction_palette_candidate, system_interaction_palette_candidate_style_ids,
    validate_system_interaction_palette_candidate_registry,
};

const EVENTS: [&str; 3] = ["confirm", "error", "warning"];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory argument is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    validate_system_interaction_palette_candidate_registry()?;
    let styles = system_interaction_palette_candidate_style_ids()?;
    if styles.len() != 128 {
        return Err("candidate style denominator drift".into());
    }
    fs::create_dir_all(output.join("audio"))?;
    let mut items = Vec::with_capacity(EVENTS.len() * styles.len());
    for event_id in EVENTS {
        for style_id in &styles {
            let rendered = render_system_interaction_palette_candidate(event_id, style_id)?;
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
        "renderer_version": "system-interaction-palette-qualification-renderer-v1",
        "source_registry_payload_sha256": "dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774",
        "event_ids": EVENTS,
        "event_count": EVENTS.len(),
        "style_count": styles.len(),
        "candidate_style_count": 112,
        "expected_item_count": 384,
        "items": items,
        "qualification_granted": false,
        "production_exposure_allowed": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({
            "status": "rendered_unqualified_palette_matrix",
            "output": output,
            "itemCount": 384,
            "qualificationGranted": false,
        })
    );
    Ok(())
}
