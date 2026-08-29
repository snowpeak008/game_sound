use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::render_system_interaction_role_repair_candidate;

struct Case {
    event_id: &'static str,
    label_zh: &'static str,
    purpose_zh: &'static str,
    sound_logic_zh: &'static str,
    repair_goal_zh: &'static str,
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
    let mut items = Vec::new();
    for (index, case) in cases().iter().enumerate() {
        let rendered = render_system_interaction_role_repair_candidate(case.event_id)?;
        let relative_path = format!("{:02}-{}.wav", index + 1, case.event_id);
        fs::write(output.join(&relative_path), &rendered.wav_bytes)?;
        items.push(json!({
            "item_id": format!("role-repair-{}", case.event_id),
            "event_id": case.event_id,
            "label_zh": case.label_zh,
            "purpose_zh": case.purpose_zh,
            "sound_logic_zh": case.sound_logic_zh,
            "repair_goal_zh": case.repair_goal_zh,
            "must_not_zh": case.must_not_zh,
            "relative_path": relative_path,
            "family_id": rendered.family_id,
            "family_fingerprint_sha256": rendered.family_fingerprint_sha256,
            "event_structure_id": rendered.event_structure_id,
            "production_audio_sha256": rendered.production_audio_sha256,
            "production_activity_regions_ms": rendered.production_activity_regions_ms,
            "candidate_activity_regions_ms": rendered.candidate_activity_regions_ms,
            "shared_dimension_ids": rendered.shared_dimension_ids,
            "frames": rendered.frames,
            "sample_rate_hz": 48_000,
            "channels": 2,
            "sample_width_bits": 24
        }));
    }
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&json!({
            "schema_version": "1.0.0",
            "package_id": "sfx-batch45-system-interaction-a-family-role-repair-v1",
            "purpose": "five_single_candidate_role_repairs_against_batch42_production",
            "generation_backend": "isolated_rust_dsp_a_family_role_repair",
            "production_audio_modified": false,
            "retired_b_family_used": false,
            "third_family_created": false,
            "candidate_count": 5,
            "items": items,
            "human_review_complete": false,
            "suite_style_standard_granted": false
        }))?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_batch45_role_repairs","candidateCount":5,"output":output})
    );
    Ok(())
}

fn cases() -> [Case; 5] {
    [
        Case {
            event_id: "toggle_on",
            label_zh: "开关：开启",
            purpose_zh: "设置已经从关闭切换为开启。",
            sound_logic_zh: "接触 → 明确向上移动 → 稳定落位；两段活动，方向为开启。",
            repair_goal_zh: "上一轮逻辑可理解但音色很差；本条恢复420 ms production结构并去除嘈杂开关材质。",
            must_not_zh: "不能像确认、警告、掉落或两次无关提示。",
        },
        Case {
            event_id: "toggle_off",
            label_zh: "开关：关闭",
            purpose_zh: "设置已经从开启切换为关闭。",
            sound_logic_zh: "接触 → 明确向下移动 → 稳定落位；与开启方向相反。",
            repair_goal_zh: "上一轮语义正确但舒适度1；只改善声音材质，不改变关闭逻辑。",
            must_not_zh: "不能像失败、危险、重击或突然截断。",
        },
        Case {
            event_id: "hover",
            label_zh: "悬停反馈",
            purpose_zh: "极轻提示指针首次进入可交互目标。",
            sound_logic_zh: "180 ms内一次低刺激柔和触点，立即结束。",
            repair_goal_zh: "上一轮语义正确但舒适度1；移除空气噪声触点，改用A家族的清洁微控件角色。",
            must_not_zh: "不能像确认、消息通知、重击或随机噪点。",
        },
        Case {
            event_id: "progress_increment",
            label_zh: "进度增加一格",
            purpose_zh: "离散进度增加一个单位，但任务尚未完成。",
            sound_logic_zh: "一次短移动 → 一次轻落位；可重复且没有庆祝感。",
            repair_goal_zh: "上一轮语义正确但听感差；恢复production双活动区并移除噪声式双击。",
            must_not_zh: "不能像任务完成、成就、循环加载或错误。",
        },
        Case {
            event_id: "workflow_step_advanced",
            label_zh: "流程进入下一步",
            purpose_zh: "流程离开当前步骤，并在下一阶段落位。",
            sound_logic_zh: "连续前进运动 → 明确间隔 → 新位置落位；只有两段，不是三段奖励音。",
            repair_goal_zh: "上一轮A音色可接受但逻辑错误；本条严格恢复Batch42的110–265/360–450 ms两段结构。",
            must_not_zh: "不能像成就、普通确认、三连提示或无规则音阶。",
        },
    ]
}
