use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_SHA256, SystemInteractionEventId,
    SystemInteractionStandardTemplateV1, SystemInteractionTemplateMode,
    SystemInteractionTemplateRequestV1, SystemInteractionTemplateService,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    fs::create_dir_all(&output)?;
    let service = SystemInteractionTemplateService::new();
    let events = [
        SystemInteractionEventId::Hover,
        SystemInteractionEventId::ProgressIncrement,
        SystemInteractionEventId::WorkflowStepAdvanced,
        SystemInteractionEventId::DeleteCommit,
        SystemInteractionEventId::PanelClose,
        SystemInteractionEventId::Denied,
        SystemInteractionEventId::Achievement,
    ];
    let mut items = Vec::with_capacity(events.len());
    for (index, event_id) in events.into_iter().enumerate() {
        let request = SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: format!("batch32-production-{}", event_id.as_str()),
            mode: SystemInteractionTemplateMode::Standard,
            standard: Some(SystemInteractionStandardTemplateV1 {
                event_id,
                style_id: "neutral_clear--balanced".to_owned(),
            }),
            custom: None,
        };
        let rendered = service.render(&request)?;
        let relative_path = format!("{:02}-{}.wav", index + 1, event_id.as_str());
        fs::write(output.join(&relative_path), rendered.wav_bytes)?;
        items.push(json!({
            "event_id": event_id.as_str(),
            "style_id": rendered.resolution.style_id,
            "relative_path": relative_path,
            "production_ready": rendered.resolution.production_ready,
            "reviewed_anchor_expansion_payload_sha256": rendered.resolution.reviewed_anchor_expansion_payload_sha256,
        }));
    }
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch32-reviewed-anchor-cell-promotion-v1",
        "purpose": "exact_human_reviewed_anchor_production_verification",
        "reviewed_anchor_expansion_payload_sha256": SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_SHA256,
        "item_count": items.len(),
        "items": items,
        "machine_scores_can_promote": false,
        "qualification_granted_for_unlisted_cells": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_reviewed_anchor_cell_promotion","output":output,"itemCount":items.len()})
    );
    Ok(())
}
