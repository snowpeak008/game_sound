use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_SHA256, SystemInteractionEventId,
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
    let cases = [
        (SystemInteractionEventId::Confirm, 900_u32),
        (SystemInteractionEventId::Error, 900),
        (SystemInteractionEventId::Warning, 1_100),
        (SystemInteractionEventId::Notification, 280),
    ];
    let mut items = Vec::with_capacity(cases.len());
    for (index, (event_id, target_ms)) in cases.into_iter().enumerate() {
        let request = SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: format!("batch30-production-{}", event_id.as_str()),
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
            "relative_path": relative_path,
            "target_ms": target_ms,
            "style_id": rendered.resolution.style_id,
            "production_ready": rendered.resolution.production_ready,
            "sample_rate_hz": rendered.sample_rate_hz,
            "channels": rendered.channels,
            "sample_width_bits": rendered.sample_width_bits,
        }));
    }
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch30-notification-gain-balance-and-cell-promotion-v1",
        "purpose": "deterministic_production_cell_promotion_verification",
        "generation_backend": "system_interaction_template_service_rust",
        "model_generation_used": false,
        "external_asset_used": false,
        "style_id": "neutral_clear--balanced",
        "event_style_override_sha256": SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_SHA256,
        "reviewed_candidate_sha256": "7d9fb7cab0038c4bd246636adea028393e5c1c2ed90fc6d417ff5d6869250d4b",
        "human_response_sha256": "7fcb6a5f658dcab89b3a5eaf4db948979e6e11cb104f443bce48de082ea74e95",
        "gain_db_milli": 1500,
        "item_count": items.len(),
        "items": items,
        "machine_scores_can_promote": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_notification_cell_promotion","output":output,"itemCount":items.len()})
    );
    Ok(())
}
