use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_SHA256, SystemInteractionEventId,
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
    let request = SystemInteractionTemplateRequestV1 {
        schema_version: "1.0.0".to_owned(),
        request_id: "batch40-select-neutral-production".to_owned(),
        mode: SystemInteractionTemplateMode::Standard,
        standard: Some(SystemInteractionStandardTemplateV1 {
            event_id: SystemInteractionEventId::Select,
            style_id: "neutral_clear--balanced".to_owned(),
        }),
        custom: None,
    };
    let rendered = SystemInteractionTemplateService::new().render(&request)?;
    let relative_path = "01-select-neutral.wav";
    fs::write(output.join(relative_path), rendered.wav_bytes)?;
    let index = json!({
        "schema_version":"1.0.0",
        "package_id":"sfx-batch40-select-neutral-cell-promotion-v1",
        "purpose":"exact_batch39_human_reviewed_select_production_verification",
        "event_id":"select",
        "style_id":"neutral_clear--balanced",
        "relative_path":relative_path,
        "renderer_version":"select-designed-earcon-dsp-v1",
        "reviewed_candidate_sha256":"81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f",
        "human_response_sha256":"b4fc746b301aec68b783b3814142d3a180e636e8701cd4aa7a34ba6ca9602007",
        "human_analysis_sha256":"58f235a96398bc6dd05420969b89ce644829c72fa9953b66d7c11fdc2f05dfe6",
        "sound_expression_authority_payload_sha256":SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_SHA256,
        "qualified_style_count":1,
        "unlisted_select_styles_qualified":false,
        "ai_role":"classification_only",
        "machine_scores_can_promote":false,
        "qualification_granted":true
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_select_neutral_cell_promotion","output":output,"qualificationGranted":true})
    );
    Ok(())
}
