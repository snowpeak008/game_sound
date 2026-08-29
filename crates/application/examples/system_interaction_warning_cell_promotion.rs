use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_SHA256, SystemInteractionEventId,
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
    let request = SystemInteractionTemplateRequestV1 {
        schema_version: "1.0.0".to_owned(),
        request_id: "batch38-warning-neutral-production".to_owned(),
        mode: SystemInteractionTemplateMode::Standard,
        standard: Some(SystemInteractionStandardTemplateV1 {
            event_id: SystemInteractionEventId::Warning,
            style_id: "neutral_clear--balanced".to_owned(),
        }),
        custom: None,
    };
    let rendered = service.render(&request)?;
    let relative_path = "01-warning-neutral.wav";
    fs::write(output.join(relative_path), rendered.wav_bytes)?;
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch38-warning-neutral-cell-promotion-v1",
        "purpose": "exact_batch37_human_reviewed_warning_production_verification",
        "event_id": "warning",
        "style_id": "neutral_clear--balanced",
        "relative_path": relative_path,
        "renderer_version": "warning-semantic-architecture-redesign-dsp-v1",
        "reviewed_candidate_sha256": "ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038",
        "human_response_sha256": "36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e",
        "human_analysis_sha256": "6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1",
        "cross_style_semantic_scope_payload_sha256": SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_SHA256,
        "qualified_style_count": 1,
        "unlisted_warning_styles_qualified": false,
        "machine_scores_can_promote": false,
        "qualification_granted": true,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_warning_neutral_cell_promotion","output":output,"qualificationGranted":true})
    );
    Ok(())
}
