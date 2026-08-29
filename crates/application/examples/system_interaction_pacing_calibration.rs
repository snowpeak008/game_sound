use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::render_system_interaction_pacing_repair_candidate;

struct Case {
    event_id: &'static str,
    label_zh: &'static str,
    purpose_zh: &'static str,
    topology_zh: &'static str,
    pacing_goal_zh: &'static str,
    human_anchor: bool,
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
        let rendered = render_system_interaction_pacing_repair_candidate(case.event_id)?;
        let relative_path = format!("{:02}-{}.wav", index + 1, case.event_id);
        fs::write(output.join(&relative_path), &rendered.wav_bytes)?;
        items.push(json!({
            "item_id": format!("pacing-repair-{}", case.event_id),
            "event_id": case.event_id,
            "label_zh": case.label_zh,
            "purpose_zh": case.purpose_zh,
            "topology_zh": case.topology_zh,
            "pacing_goal_zh": case.pacing_goal_zh,
            "human_anchor": case.human_anchor,
            "relative_path": relative_path,
            "source_family_id": rendered.source_family_id,
            "source_family_fingerprint_sha256": rendered.source_family_fingerprint_sha256,
            "pacing_profile_id": rendered.pacing_profile_id,
            "pacing_profile_fingerprint_sha256": rendered.pacing_profile_fingerprint_sha256,
            "event_structure_id": rendered.event_structure_id,
            "source_audio_sha256": rendered.source_audio_sha256,
            "source_activity_regions_ms": rendered.source_activity_regions_ms,
            "target_activity_regions_ms": rendered.target_activity_regions_ms,
            "candidate_activity_regions_ms": rendered.candidate_activity_regions_ms,
            "active_ratio_permille": rendered.active_ratio_permille,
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
            "package_id": "sfx-batch46-system-interaction-perceptual-pacing-v1",
            "purpose": "shared_perceptual_pacing_calibration_with_three_human_anchors",
            "generation_backend": "isolated_rust_dsp_a_family_pacing_repair",
            "source_batch45_audio_modified": false,
            "finished_wav_time_stretch_used": false,
            "pitch_only_speed_change_used": false,
            "total_duration_changed": false,
            "candidate_count": 5,
            "human_anchor_count": 3,
            "items": items,
            "human_review_complete": false,
            "pacing_standard_granted": false
        }))?,
    )?;
    println!(
        "{}",
        json!({"status":"rendered_batch46_pacing_calibration","candidateCount":5,"humanAnchorCount":3,"output":output})
    );
    Ok(())
}

fn cases() -> [Case; 5] {
    [
        Case {
            event_id: "toggle_on",
            label_zh: "开关：开启",
            purpose_zh: "设置已经从关闭切换为开启。",
            topology_zh: "两段：接触并向上移动 → 稳定落位。",
            pacing_goal_zh: "保持420 ms总响应，但让动作本体由125 ms增加到235 ms。",
            human_anchor: true,
        },
        Case {
            event_id: "toggle_off",
            label_zh: "开关：关闭（自动镜像门禁）",
            purpose_zh: "设置已经从开启切换为关闭。",
            topology_zh: "与开启相同的两段时间语言，音高方向相反。",
            pacing_goal_zh: "由toggle on的同一节奏规则自动镜像，不增加人工试听。",
            human_anchor: false,
        },
        Case {
            event_id: "hover",
            label_zh: "悬停反馈",
            purpose_zh: "极轻提示指针首次进入可交互目标。",
            topology_zh: "一次柔和触点，无确认和提交感。",
            pacing_goal_zh: "保持180 ms总响应，将可听动作由30 ms增加到100 ms。",
            human_anchor: true,
        },
        Case {
            event_id: "progress_increment",
            label_zh: "进度增加一格（自动同类门禁）",
            purpose_zh: "离散进度增加一个单位，但任务尚未完成。",
            topology_zh: "短移动 → 轻落位，两段且没有庆祝感。",
            pacing_goal_zh: "采用同一离散推进时间规则，不增加人工试听。",
            human_anchor: false,
        },
        Case {
            event_id: "workflow_step_advanced",
            label_zh: "流程进入下一步",
            purpose_zh: "流程离开当前步骤，并在下一阶段落位。",
            topology_zh: "连续前进运动 → 明确间隔 → 新位置落位，仍为两段。",
            pacing_goal_zh: "保持720 ms总响应，将可听动作由245 ms增加到430 ms。",
            human_anchor: true,
        },
    ]
}
