use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    DryTactileToggleRadiatingCandidateRenderer, SystemInteractionCandidatePipeline,
    SystemInteractionCandidateReviewPackV1, SystemInteractionEventId,
    SystemInteractionEventScoreV1, SystemInteractionProductionCellTargetV1,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }

    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .ok_or("workspace root unavailable")?
        .to_path_buf();
    let anchor = SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-anchor.v1.json"
    ))?;
    let candidate = SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-toggle-radiating-candidate.v1.json"
    ))?;
    let outcome =
        SystemInteractionCandidatePipeline::new(DryTactileToggleRadiatingCandidateRenderer)
            .execute(&anchor, &candidate)?;
    if !outcome.receipt().passed
        || !outcome.receipt().review_pack_allowed
        || !outcome.receipt().causal_phase_legibility_passed
        || !outcome.receipt().causal_radiation_passed
    {
        return Err(format!(
            "machine preflight blocked candidate: {:?}",
            outcome.receipt()
        )
        .into());
    }
    let receipt = outcome.receipt().clone();
    let pack = SystemInteractionCandidateReviewPackV1::build(
        SystemInteractionProductionCellTargetV1 {
            event_id: SystemInteractionEventId::ToggleOn,
            style_id: "mechanical_tactile--balanced".to_owned(),
        },
        vec![outcome.into_review_candidate()?],
    )?;
    let rust_manifest = pack.manifest().clone();
    let item = rust_manifest
        .items
        .first()
        .ok_or("review pack item missing")?;
    let candidate_wav = pack.read_audio(&rust_manifest.package_sha256, &item.slot_id)?;

    let accepted_anchor = workspace.join(
        "outputs/sfx-batch52/theme-vocabulary-representative-v1/03-dry_tactile-item_docked.wav",
    );
    let accepted_anchor_bytes = fs::read(&accepted_anchor)?;
    let accepted_anchor_sha256 = "cf780365b3b37917165556fb9eb75367b261a0202fcf609de053e3917cada44b";

    let review_html = include_str!("../../../tools/sfx/system_interaction_candidate_review.html")
        .replace(
            "机器门禁已经确认文件、事件分段、连续状态和因果阶段可听性成立；你只判断人耳能否听懂、因果是否自然、是否能进入产品。",
            "机器门禁已经确认文件、事件分段、连续状态、因果阶段和辐射清晰度成立；你只判断修复后的实听是否仍发闷、动作是否完整、是否能进入产品。",
        )
        .replace(
            "手指施力 → 拨杆带阻力移动 → 越过卡点 → 很短的稳定落位。",
            "聚合物控件受压并经过短预行程 → 同一机构越过中心卡点 → 受阻尼稳定落位。",
        )
        .replace(
            "约 0.45 秒；高频重复使用，不应拖沓或刺耳。",
            "文件约 0.34 秒，有效机械动作约 0.24 秒；高频重复使用，不应拖沓或刺耳。",
        )
        .replace(
            "两次独立撞击、白噪声、鼓点、木块、抽屉滑动、金属重击、电子提示音。",
            "隔着遮挡物的闷感、低频声团、放气、持续嗡声、木材或抽屉摩擦、散落咔哒、两次独立撞击、金属重击、电子提示音。",
        )
        .replace(
            "听成一个连续的开关动作；卡点属于同一拨杆运动，结尾不出现松散的第二声。",
            "听成一个清楚、连续的开关动作；按压与卡点都能听全，没有隔挡闷感，也没有为修复而变成刺耳金属 click。",
        )
        .replace(
            "候选：拨动开关至开启",
            "修复候选：拨动开关至开启",
        );
    for stale in [
        "约 0.45 秒",
        "两次独立撞击、白噪声、鼓点、木块、抽屉滑动、金属重击、电子提示音。",
        "<strong>候选：拨动开关至开启</strong>",
    ] {
        if review_html.contains(stale) {
            return Err(format!("review brief replacement is incomplete: {stale}").into());
        }
    }

    fs::create_dir_all(&output)?;
    fs::write(output.join("candidate_01.wav"), candidate_wav)?;
    fs::write(output.join("anchor-item-docked.wav"), accepted_anchor_bytes)?;
    fs::write(output.join("review.html"), review_html)?;
    fs::write(
        output.join("rust-review-pack-manifest.json"),
        serde_json::to_vec_pretty(&rust_manifest)?,
    )?;
    fs::write(
        output.join("machine-preflight-receipt.json"),
        serde_json::to_vec_pretty(&receipt)?,
    )?;
    let public_manifest = json!({
        "schema_version": "1.0.0",
        "package_id": rust_manifest.package_id,
        "purpose": "system_interaction_candidate_human_review",
        "review_contract": "system_interaction_candidate_v1",
        "theme_id": rust_manifest.theme_id,
        "anchor_event_id": rust_manifest.anchor_event_id,
        "production_target": rust_manifest.production_target,
        "production_reachable": false,
        "machine_preflight_passed": true,
        "causal_phase_legibility_passed": true,
        "causal_radiation_passed": true,
        "review_pack_allowed": true,
        "research_basis": "BATCH62-dry-tactile-toggle-physical-event-research.md",
        "repair_basis": "BATCH63-system-interaction-radiation-gate-and-renderer-repair-report.md",
        "accepted_anchor_wav_sha256": accepted_anchor_sha256,
        "items": [{
            "slot_id": item.slot_id,
            "candidate_event_id": item.candidate_event_id,
            "candidate_score_sha256": item.candidate_score_sha256,
            "candidate_wav_sha256": item.candidate_wav_sha256,
            "preflight_receipt_sha256": item.preflight_receipt_sha256,
        }],
        "human_review_complete": false,
        "internal_stable_quality_granted": false,
    });
    fs::write(
        output.join("review-manifest.json"),
        serde_json::to_vec_pretty(&public_manifest)?,
    )?;
    println!(
        "{}",
        json!({
            "status": "machine_approved_review_pack_ready",
            "output": output,
            "packageId": public_manifest["package_id"],
            "candidateWavSha256": item.candidate_wav_sha256,
            "detectedOnsetTimesMs": receipt.detected_onset_times_ms,
            "causalPhaseLegibilityPassed": receipt.causal_phase_legibility_passed,
            "causalRadiationPassed": receipt.causal_radiation_passed,
            "productionReachable": false,
        })
    );
    Ok(())
}
