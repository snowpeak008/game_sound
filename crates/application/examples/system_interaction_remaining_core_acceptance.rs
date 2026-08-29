use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    SystemInteractionEventId, SystemInteractionStandardTemplateV1, SystemInteractionTemplateMode,
    SystemInteractionTemplateRequestV1, SystemInteractionTemplateService,
};

struct Case {
    event_id: SystemInteractionEventId,
    label_zh: &'static str,
    purpose_zh: &'static str,
    trigger_zh: &'static str,
    sound_logic_zh: &'static str,
    must_not_zh: &'static str,
}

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
    let cases = cases();
    let mut items = Vec::with_capacity(cases.len());
    for (index, case) in cases.into_iter().enumerate() {
        let rendered = service.render(&SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: format!("batch42-{}", case.event_id.as_str()),
            mode: SystemInteractionTemplateMode::Standard,
            standard: Some(SystemInteractionStandardTemplateV1 {
                event_id: case.event_id,
                style_id: "neutral_clear--balanced".to_owned(),
            }),
            custom: None,
        })?;
        let relative_path = format!("{:02}-{}.wav", index + 1, case.event_id.as_str());
        fs::write(output.join(&relative_path), rendered.wav_bytes)?;
        items.push(json!({
            "item_id": format!("remaining-core-{}", case.event_id.as_str()),
            "event_id": case.event_id.as_str(),
            "label_zh": case.label_zh,
            "purpose_zh": case.purpose_zh,
            "trigger_zh": case.trigger_zh,
            "sound_logic_zh": case.sound_logic_zh,
            "must_not_zh": case.must_not_zh,
            "relative_path": relative_path,
            "style_id": rendered.resolution.style_id,
            "resolution_engine": rendered.resolution.resolution_engine,
            "production_ready": rendered.resolution.production_ready,
            "raw_dsp_controls_exposed": rendered.resolution.raw_dsp_controls_exposed,
            "sound_expression_authority_payload_sha256": rendered.resolution.sound_expression_authority_payload_sha256,
            "sample_rate_hz": rendered.sample_rate_hz,
            "channels": rendered.channels,
            "sample_width_bits": rendered.sample_width_bits,
        }));
    }
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&json!({
            "schema_version": "1.0.0",
            "package_id": "sfx-batch42-remaining-system-event-strict-acceptance-v1",
            "purpose": "single_bounded_remaining_system_event_strict_acceptance",
            "generation_backend": "system_interaction_template_service_rust_production",
            "model_generation_used": false,
            "external_asset_used": false,
            "candidate_generation_used": false,
            "style_id": "neutral_clear--balanced",
            "item_count": 10,
            "items": items,
            "human_review_complete": false,
            "qualification_granted": false
        }))?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_remaining_core_acceptance","output":output,"itemCount":10,"qualificationGranted":false})
    );
    Ok(())
}

fn cases() -> [Case; 10] {
    [
        Case {
            event_id: SystemInteractionEventId::ToggleOn,
            label_zh: "开关：开启",
            purpose_zh: "让用户确认一个二态设置已经从关闭切换为开启。",
            trigger_zh: "开关状态真正提交为 ON 的瞬间，只播放一次。",
            sound_logic_zh: "轻触起音 → 明确向上或变亮的状态移动 → 短促稳定落位；整体应像开启而不是完成任务。",
            must_not_zh: "不能像错误、警告、物体掉落、连续加载或普通确认双音。",
        },
        Case {
            event_id: SystemInteractionEventId::ToggleOff,
            label_zh: "开关：关闭",
            purpose_zh: "让用户确认一个二态设置已经从开启切换为关闭。",
            trigger_zh: "开关状态真正提交为 OFF 的瞬间，只播放一次。",
            sound_logic_zh: "轻触起音 → 明确向下或收暗的状态移动 → 短促稳定落位；应与开启形成方向相反但同属一套控件。",
            must_not_zh: "不能像操作失败、危险警告、沉重撞击或音频被突然截断。",
        },
        Case {
            event_id: SystemInteractionEventId::PanelOpen,
            label_zh: "面板：打开",
            purpose_zh: "表达抽屉、侧栏、菜单或信息面板已经展开并可操作。",
            trigger_zh: "面板开始出现并最终到达展开位置的一次过渡。",
            sound_logic_zh: "起始触点 → 一段连续但很短的展开运动 → 柔和落位；需要听出从收拢到展开的单一动作。",
            must_not_zh: "不能像木头拟音、物体撞倒、普通消息、两次无关点击或无限循环。",
        },
        Case {
            event_id: SystemInteractionEventId::PanelClose,
            label_zh: "面板：关闭",
            purpose_zh: "表达抽屉、侧栏、菜单或信息面板已经收拢离开。",
            trigger_zh: "面板从展开状态退出并到达关闭位置的一次过渡。",
            sound_logic_zh: "开始收拢 → 连续向内/向下的短运动 → 干净终止；应与打开方向相反且没有残留尾巴。",
            must_not_zh: "不能像错误提示、删除、重物落地、连续三次点击或机械故障。",
        },
        Case {
            event_id: SystemInteractionEventId::Hover,
            label_zh: "悬停反馈",
            purpose_zh: "极轻地提示指针当前经过了一个可交互目标。",
            trigger_zh: "指针首次进入可交互区域时；快速移动经过多个目标也不应造成强干扰。",
            sound_logic_zh: "一次极短、低强度、边缘柔和的微小触点；立即结束，不表达提交、成功或失败。",
            must_not_zh: "不能像确认、选择落位、金属弹片、按键重击、消息通知或随机噪点。",
        },
        Case {
            event_id: SystemInteractionEventId::ProgressIncrement,
            label_zh: "进度增加一格",
            purpose_zh: "提示离散进度增加了一个单位，但任务尚未完成。",
            trigger_zh: "进度条、计数器或分步下载每增加一个可见增量时。",
            sound_logic_zh: "短小移动 → 轻量落位；可以连续重复而不累积成警报，单次不能带完成庆祝感。",
            must_not_zh: "不能像最终完成、成就解锁、持续加载循环、错误或连续杂乱多击。",
        },
        Case {
            event_id: SystemInteractionEventId::WorkflowStepAdvanced,
            label_zh: "流程进入下一步",
            purpose_zh: "提示向导、配置或审批流程成功离开当前步骤并进入下一步骤。",
            trigger_zh: "下一步已经被接受并切换页面或阶段时，只播放一次。",
            sound_logic_zh: "明确前进运动 → 很短的阶段间隔 → 新位置落位；比进度增加更完整，但不是任务总完成。",
            must_not_zh: "不能像返回上一步、普通确认、完成奖励、滚动列表或无规则三连击。",
        },
        Case {
            event_id: SystemInteractionEventId::DeleteCommit,
            label_zh: "删除已提交",
            purpose_zh: "表达删除操作已经不可逆地执行完成，而不是仅打开确认框。",
            trigger_zh: "用户确认删除且数据真正移除后的瞬间。",
            sound_logic_zh: "短促起音 → 内容快速消解/收缩 → 在较低位置干净终止；动作必须单向结束。",
            must_not_zh: "不能像严重错误、拒绝执行、面板关闭、玻璃破碎、爆炸或可撤销选择。",
        },
        Case {
            event_id: SystemInteractionEventId::Denied,
            label_zh: "操作被拒绝",
            purpose_zh: "明确告诉用户当前操作没有执行，通常因为权限或状态不允许。",
            trigger_zh: "系统在执行前拒绝请求的瞬间，不代表程序出错。",
            sound_logic_zh: "一次尝试触点 → 明确阻挡/回绝 → 低位短终止；需要像被挡住，而不是系统崩溃。",
            must_not_zh: "不能像成功确认、普通错误、危险警报、门锁拟音、沉重拳击或重复责备。",
        },
        Case {
            event_id: SystemInteractionEventId::Achievement,
            label_zh: "成就解锁",
            purpose_zh: "表达一个稀有、正向、值得注意的阶段性成就已经获得。",
            trigger_zh: "成就条件完成并正式授予时，只播放一次。",
            sound_logic_zh: "多段逐步上升 → 能量持续累积 → 在清晰高位完成；应比确认更完整、更有奖励感。",
            must_not_zh: "不能像普通确认、消息通知、警告、未完成进度、随机旋律片段或过长音乐。",
        },
    ]
}
