use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::render_system_interaction_sonic_family_candidate;

struct Case {
    event_id: &'static str,
    label_zh: &'static str,
    purpose_zh: &'static str,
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

    let families = ["coherent-clear-resonant-v1", "coherent-soft-tactile-v1"];
    let cases = cases();
    let mut rendered_families = Vec::with_capacity(families.len());
    for (family_index, family_id) in families.into_iter().enumerate() {
        let family_dir = format!("family-{}", family_index + 1);
        fs::create_dir(output.join(&family_dir))?;
        let mut items = Vec::with_capacity(cases.len());
        for (event_index, case) in cases.iter().enumerate() {
            let rendered =
                render_system_interaction_sonic_family_candidate(case.event_id, family_id)?;
            let relative_path = format!(
                "{}/{:02}-{}.wav",
                family_dir,
                event_index + 1,
                case.event_id
            );
            fs::write(output.join(&relative_path), &rendered.wav_bytes)?;
            items.push(json!({
                "event_id": case.event_id,
                "label_zh": case.label_zh,
                "purpose_zh": case.purpose_zh,
                "sound_logic_zh": case.sound_logic_zh,
                "must_not_zh": case.must_not_zh,
                "relative_path": relative_path,
                "event_structure_id": rendered.event_structure_id,
                "family_id": rendered.family_id,
                "family_fingerprint_sha256": rendered.family_fingerprint_sha256,
                "shared_dimension_ids": rendered.shared_dimension_ids,
                "frames": rendered.frames,
                "sample_rate_hz": 48_000,
                "channels": 2,
                "sample_width_bits": 24
            }));
        }
        rendered_families.push(json!({
            "family_id": family_id,
            "items": items
        }));
    }
    fs::write(
        output.join("rust-index.json"),
        serde_json::to_vec_pretty(&json!({
            "schema_version": "1.0.0",
            "package_id": "sfx-batch44-system-interaction-sonic-family-ab-v1",
            "purpose": "bounded_two_family_full_suite_human_selection",
            "generation_backend": "isolated_rust_dsp_sonic_family_candidate",
            "production_audio_modified": false,
            "model_generation_used": false,
            "external_asset_used": false,
            "family_count": 2,
            "event_count_per_family": 10,
            "families": rendered_families,
            "human_review_complete": false,
            "suite_style_standard_granted": false
        }))?,
    )?;
    println!(
        "{}",
        json!({
            "status": "rendered_batch44_sonic_family_candidates",
            "output": output,
            "familyCount": 2,
            "eventCountPerFamily": 10,
            "suiteStyleStandardGranted": false
        })
    );
    Ok(())
}

fn cases() -> [Case; 10] {
    [
        Case {
            event_id: "toggle_on",
            label_zh: "开关：开启",
            purpose_zh: "设置从关闭切换为开启。",
            sound_logic_zh: "轻触起音 → 向上/变亮移动 → 稳定落位。",
            must_not_zh: "不能像错误、警告、掉落或普通确认。",
        },
        Case {
            event_id: "toggle_off",
            label_zh: "开关：关闭",
            purpose_zh: "设置从开启切换为关闭。",
            sound_logic_zh: "轻触起音 → 向下/收暗移动 → 稳定落位。",
            must_not_zh: "不能像失败、危险、重击或突然截断。",
        },
        Case {
            event_id: "panel_open",
            label_zh: "面板：打开",
            purpose_zh: "面板展开并进入可操作状态。",
            sound_logic_zh: "起始触点 → 短暂展开运动 → 柔和落位。",
            must_not_zh: "不能像两次无关点击、物体撞倒或循环。",
        },
        Case {
            event_id: "panel_close",
            label_zh: "面板：关闭",
            purpose_zh: "面板收拢并退出。",
            sound_logic_zh: "开始收拢 → 向内/向下运动 → 干净终止。",
            must_not_zh: "不能像错误、删除、重物落地或故障。",
        },
        Case {
            event_id: "hover",
            label_zh: "悬停反馈",
            purpose_zh: "极轻提示指针进入可交互目标。",
            sound_logic_zh: "一次极短、低强度、柔和触点后立即结束。",
            must_not_zh: "不能像确认、重击、通知或随机噪点。",
        },
        Case {
            event_id: "progress_increment",
            label_zh: "进度增加一格",
            purpose_zh: "离散进度增加一格但任务尚未完成。",
            sound_logic_zh: "短小移动 → 轻量落位，可重复但不庆祝。",
            must_not_zh: "不能像最终完成、成就、加载循环或错误。",
        },
        Case {
            event_id: "workflow_step_advanced",
            label_zh: "流程进入下一步",
            purpose_zh: "流程离开当前步骤并进入下一阶段。",
            sound_logic_zh: "前进运动 → 短阶段间隔 → 新位置落位。",
            must_not_zh: "不能像普通确认、完成奖励或无规则连击。",
        },
        Case {
            event_id: "delete_commit",
            label_zh: "删除已提交",
            purpose_zh: "删除操作已不可逆执行完成。",
            sound_logic_zh: "短促起音 → 快速消解/收缩 → 低位终止。",
            must_not_zh: "不能像严重错误、拒绝、爆炸或面板关闭。",
        },
        Case {
            event_id: "denied",
            label_zh: "操作被拒绝",
            purpose_zh: "请求因权限或状态不允许而未执行。",
            sound_logic_zh: "尝试触点 → 明确阻挡/回绝 → 低位短终止。",
            must_not_zh: "不能像成功、系统崩溃、门锁或拳击。",
        },
        Case {
            event_id: "achievement",
            label_zh: "成就解锁",
            purpose_zh: "稀有、正向的阶段成就已获得。",
            sound_logic_zh: "多段逐步上升 → 累积 → 高位清晰完成。",
            must_not_zh: "不能像普通确认、通知、警告或随机旋律。",
        },
    ]
}
