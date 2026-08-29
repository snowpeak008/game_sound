use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::render_system_interaction_style_function_candidate;

struct StyleCase {
    style_id: &'static str,
    label_zh: &'static str,
    style_intent_zh: &'static str,
    pollution_must_not_zh: &'static str,
}

struct EventCase {
    event_id: &'static str,
    label_zh: &'static str,
    purpose_zh: &'static str,
    semantic_must_not_zh: &'static str,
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
    for (event_index, event) in events().iter().enumerate() {
        for (style_index, style) in styles().iter().enumerate() {
            let rendered =
                render_system_interaction_style_function_candidate(style.style_id, event.event_id)?;
            let relative_path = format!(
                "{:02}-{:02}-{}--{}.wav",
                event_index + 1,
                style_index + 1,
                event.event_id,
                style.style_id.split("--").next().unwrap_or("style")
            );
            fs::write(output.join(&relative_path), &rendered.wav_bytes)?;
            items.push(json!({
                "item_id": format!("style-function-{}--{}", event.event_id, style.style_id),
                "event_id": event.event_id,
                "event_label_zh": event.label_zh,
                "purpose_zh": event.purpose_zh,
                "semantic_must_not_zh": event.semantic_must_not_zh,
                "style_id": style.style_id,
                "style_label_zh": style.label_zh,
                "style_intent_zh": style.style_intent_zh,
                "pollution_must_not_zh": style.pollution_must_not_zh,
                "content_logic_zh": content_logic(style.style_id, event.event_id),
                "relative_path": relative_path,
                "archetype_id": rendered.archetype_id,
                "content_profile_id": rendered.content_profile_id,
                "content_profile_fingerprint_sha256": rendered.content_profile_fingerprint_sha256,
                "event_structure_id": rendered.event_structure_id,
                "planned_activity_regions_ms": rendered.planned_activity_regions_ms,
                "candidate_activity_regions_ms": rendered.candidate_activity_regions_ms,
                "expected_onset_count": rendered.expected_onset_count,
                "target_peak_dbfs": rendered.target_peak_dbfs,
                "frames": rendered.frames,
                "sample_rate_hz": 48_000,
                "channels": 2,
                "sample_width_bits": 24
            }));
        }
    }
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&json!({
            "schema_version": "1.0.0",
            "package_id": "sfx-batch48-independent-style-functional-expansion-v1",
            "purpose": "four_independent_styles_by_four_new_system_functions",
            "generation_backend": "isolated_rust_dsp_style_specific_function_composition",
            "style_count": 4,
            "new_function_count": 4,
            "candidate_count": 16,
            "shared_complete_event_skeleton_used": false,
            "style_specific_content_profiles_required": true,
            "random_seed_used": false,
            "production_audio_modified": false,
            "items": items,
            "human_review_complete": false,
            "style_function_qualification_granted": false
        }))?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_batch48_independent_styles","candidateCount":16,"output":output})
    );
    Ok(())
}

fn styles() -> [StyleCase; 4] {
    [
        StyleCase {
            style_id: "soft_round--balanced",
            label_zh: "柔和圆润",
            style_intent_zh: "圆润、低刺激、适合高频使用，但动作仍要清楚。",
            pollution_must_not_zh: "不能闷糊、像玩具气泡、带空气杂音或拖出无关尾巴。",
        },
        StyleCase {
            style_id: "crystal_tech--balanced",
            label_zh: "晶体科技",
            style_intent_zh: "清晰、轻盈、精密，具有干净的数字产品感。",
            pollution_must_not_zh: "不能像激光、魔法、玻璃破碎，也不能尖锐刺耳。",
        },
        StyleCase {
            style_id: "mechanical_tactile--balanced",
            label_zh: "机械触感",
            style_intent_zh: "有实体按键、滑动和锁扣触感，但保持整洁克制。",
            pollution_must_not_zh: "不能出现散乱金属、设备故障、工业底噪或多余撞击。",
        },
        StyleCase {
            style_id: "warm_analog--balanced",
            label_zh: "温暖模拟",
            style_intent_zh: "温暖谐波、平滑运动和自然落位，不冷硬。",
            pollution_must_not_zh: "不能有唱片噪点、持续嗡声、模糊失真或拖沓残响。",
        },
    ]
}

fn events() -> [EventCase; 4] {
    [
        EventCase {
            event_id: "save_complete",
            label_zh: "保存完成",
            purpose_zh: "当前内容已经成功写入并锁定。",
            semantic_must_not_zh: "不能像普通通知、警告、应用启动或成就。",
        },
        EventCase {
            event_id: "undo_applied",
            label_zh: "撤销完成",
            purpose_zh: "最近一次操作已经向后撤销，状态重新稳定。",
            semantic_must_not_zh: "不能像删除、失败、返回按钮或物体掉落。",
        },
        EventCase {
            event_id: "connection_established",
            label_zh: "连接建立",
            purpose_zh: "两个端点已经接触并成功建立连接。",
            semantic_must_not_zh: "不能只是两三次无关提示，也不能像来电、警报或断开。",
        },
        EventCase {
            event_id: "drag_drop_committed",
            label_zh: "拖放落位",
            purpose_zh: "物体被拾取、移动，并在目标位置可靠落下。",
            semantic_must_not_zh: "不能只有点击或撞击；不能缺少移动过程，也不能像杂物散落。",
        },
    ]
}

fn content_logic(style_id: &str, event_id: &str) -> &'static str {
    match (style_id, event_id) {
        ("soft_round--balanced", "save_complete") => "柔和压入 → 圆润完成落位。",
        ("soft_round--balanced", "undo_applied") => "柔和反向弧线 → 缓冲回位。",
        ("soft_round--balanced", "connection_established") => "两个柔和端点依次回应 → 合并成立。",
        ("soft_round--balanced", "drag_drop_committed") => "轻抬 → 平滑移动 → 软着陆。",
        ("crystal_tech--balanced", "save_complete") => "清晰数据标记 → 晶体锁定。",
        ("crystal_tech--balanced", "undo_applied") => "精密反向闪动 → 短促归位点。",
        ("crystal_tech--balanced", "connection_established") => "两个清脆端点 → 透明连接桥。",
        ("crystal_tech--balanced", "drag_drop_committed") => "晶体拾取 → 轻快运动轨迹 → 精确吸附。",
        ("mechanical_tactile--balanced", "save_complete") => "实体按键压下 → 锁扣闭合。",
        ("mechanical_tactile--balanced", "undo_applied") => "两级棘轮后退 → 定位卡止。",
        ("mechanical_tactile--balanced", "connection_established") => {
            "插头接触 → 推入到位 → 锁扣。"
        }
        ("mechanical_tactile--balanced", "drag_drop_committed") => {
            "拾取卡点 → 实体滑动 → 底座落位。"
        }
        ("warm_analog--balanced", "save_complete") => "温暖写入运动 → 谐波稳定收束。",
        ("warm_analog--balanced", "undo_applied") => "平滑模拟回卷 → 温和回到原位。",
        ("warm_analog--balanced", "connection_established") => "温暖呼叫 → 回应 → 共同收束。",
        ("warm_analog--balanced", "drag_drop_committed") => "柔和抬起 → 连续移动 → 温暖落位。",
        _ => "未定义内容逻辑。",
    }
}
