use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    SystemInteractionEventId, SystemInteractionStandardTemplateV1, SystemInteractionTemplateMode,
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
        (
            SystemInteractionEventId::Confirm,
            "确认成功",
            900_u32,
            2_u32,
        ),
        (SystemInteractionEventId::Error, "操作错误", 900, 2),
        (SystemInteractionEventId::Warning, "系统警告", 1_100, 3),
        (SystemInteractionEventId::Notification, "普通通知", 800, 1),
    ];
    let mut items = Vec::with_capacity(cases.len());
    for (index, (event_id, label_zh, target_ms, expected_onset_count)) in
        cases.into_iter().enumerate()
    {
        let request = SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: format!("batch28-production-{}", event_id.as_str()),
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
            "item_id": format!("production-{}", event_id.as_str()),
            "event_id": event_id.as_str(),
            "label_zh": label_zh,
            "expectation_zh": expectation(event_id),
            "relative_path": relative_path,
            "target_ms": target_ms,
            "expected_onset_count": expected_onset_count,
            "style_id": rendered.resolution.style_id,
            "resolution_engine": rendered.resolution.resolution_engine,
            "registry_payload_sha256": rendered.resolution.registry_payload_sha256,
            "qualification_payload_sha256": rendered.resolution.qualification_payload_sha256,
            "production_ready": rendered.resolution.production_ready,
            "raw_dsp_controls_exposed": rendered.resolution.raw_dsp_controls_exposed,
            "sample_rate_hz": rendered.sample_rate_hz,
            "channels": rendered.channels,
            "sample_width_bits": rendered.sample_width_bits,
        }));
    }
    let index = json!({
        "schema_version": "1.0.0",
        "package_id": "sfx-batch28-system-interaction-production-route-acceptance-v1",
        "purpose": "single_bounded_production_route_human_acceptance",
        "generation_backend": "system_interaction_template_service_rust",
        "model_generation_used": false,
        "external_asset_used": false,
        "style_id": "neutral_clear--balanced",
        "item_count": 4,
        "items": items,
        "human_review_complete": false,
        "qualification_granted": false,
    });
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&index)?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_production_acceptance","output":output,"itemCount":4,"qualificationGranted":false})
    );
    Ok(())
}

fn expectation(event_id: SystemInteractionEventId) -> &'static str {
    match event_id {
        SystemInteractionEventId::Confirm => {
            "两段明确上行音，表达操作成功完成；不能像错误、警告或普通通知。"
        }
        SystemInteractionEventId::Error => "两段明确下行音，表达操作错误或失败；不能像成功确认。",
        SystemInteractionEventId::Warning => {
            "三次节奏均匀的注意提示，表达需要立即关注；不能刺耳或混乱。"
        }
        SystemInteractionEventId::Notification => {
            "一次轻量提示，表达有新消息或状态变化；不能像确认成功或严重警告。"
        }
        SystemInteractionEventId::ToggleOn => {
            "一次开关开启：两段轻量触点与上行状态落位；不能像确认或警告。"
        }
        SystemInteractionEventId::ToggleOff => {
            "一次开关关闭：两段轻量触点与下行状态落位；不能像错误或物体掉落。"
        }
        SystemInteractionEventId::PanelOpen => "一次面板打开：起始触点、连续展开运动与柔和落位。",
        SystemInteractionEventId::Hover => "一次极轻、短促、低打扰的悬停提示。",
        SystemInteractionEventId::Select => "一次轻量、圆润的聚焦动作，表示条目已被选择。",
        SystemInteractionEventId::ProgressIncrement => {
            "一次进度增加反馈：短移动后落位，不表示完成。"
        }
        SystemInteractionEventId::WorkflowStepAdvanced => "一次流程前进反馈：移动、短间隔并落位。",
        SystemInteractionEventId::DeleteCommit => "一次删除完成反馈：短促消解并在低位终止。",
        SystemInteractionEventId::PanelClose => "一次面板关闭：三段下行收拢并干净落位。",
        SystemInteractionEventId::Denied => "两次低位阻挡反馈，表示操作未执行。",
        SystemInteractionEventId::Achievement => "四段逐步上行并在高位结束，表达成就解锁。",
    }
}
