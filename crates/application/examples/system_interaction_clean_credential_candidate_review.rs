use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    CleanDigitalCredentialLockCandidateRenderer, SystemInteractionCandidatePipeline,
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
        "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
    ))?;
    let candidate = SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.clean-credential-lock-candidate.v1.json"
    ))?;
    let outcome =
        SystemInteractionCandidatePipeline::new(CleanDigitalCredentialLockCandidateRenderer)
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
            event_id: SystemInteractionEventId::Confirm,
            style_id: "crystal_tech--balanced".to_owned(),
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
        "outputs/sfx-batch52/theme-vocabulary-representative-v1/02-clean_digital-data_sync_completed.wav",
    );
    let accepted_anchor_bytes = fs::read(&accepted_anchor)?;
    let accepted_anchor_sha256 = "9cd341d9cbb4a56a679c5fe7cef6749299b26e27fe272bfe9fac66f190f062a2";

    let review_html = include_str!("../../../tools/sfx/system_interaction_candidate_review.html")
        .replace("机械拨动开关 · 单条候选验收", "凭据验证并授权 · 单条候选验收")
        .replace(
            "机器门禁已经确认文件、事件分段、连续状态和因果阶段可听性成立；你只判断人耳能否听懂、因果是否自然、是否能进入产品。",
            "机器门禁已经确认文件、单一连续状态、因果阶段与辐射清晰度成立；你只判断人耳能否听懂“凭据被接受并完成授权”、声音是否自然、是否能进入产品。",
        )
        .replace("用户把一个两态开关从“关”拨到“开”。", "本地凭据或令牌验证通过，受保护操作现在可以继续。")
        .replace("反馈拨杆已经越过机械卡点，并稳定停留在开启位。", "让用户明确知道：凭据已被接受，授权状态已经锁定。")
        .replace(
            "手指施力 → 拨杆带阻力移动 → 越过卡点 → 很短的稳定落位。",
            "凭据相位对齐 → 同一信号的偏差连续收敛 → 稳定的授权锁定。",
        )
        .replace(
            "约 0.45 秒；高频重复使用，不应拖沓或刺耳。",
            "文件约 0.50 秒，有效动作约 0.40 秒；偶尔触发，应清晰但不能像成功铃声。",
        )
        .replace(
            "两次独立撞击、白噪声、鼓点、木块、抽屉滑动、金属重击、电子提示音。",
            "扫描仍在进行、数据传输、激光、魔法、警报、拾取奖励、旋律、成功铃声、两个独立音符。",
        )
        .replace(
            "听成一个连续的开关动作；卡点属于同一拨杆运动，结尾不出现松散的第二声。",
            "听成一次连续的授权状态变化；前段是校准，后段是同一信号稳定锁定，不能听成两次提示或仍在扫描。",
        )
        .replace(
            "左侧是已接受的“物体停靠”主题锚点，只用于确认同属干爽触感，不重新评分。右侧才是本次候选。建议最多三轮：先辨认事件，再听因果，最后判断连续重复是否舒适。",
            "左侧是已接受的“数据同步完成”清洁数字主题锚点，只用于确认同属一个声音家族，不重新评分。右侧才是本次候选。建议最多三轮：先辨认授权事件，再听相位收敛到锁定的因果，最后判断是否适合产品。",
        )
        .replace("主题参考：物体停靠", "主题参考：数据同步完成")
        .replace("anchor-item-docked.wav", "anchor-data-sync-completed.wav")
        .replace("候选：拨动开关至开启", "候选：凭据验证并授权")
        .replace("能明确理解为开关/拨杆被拨到位", "能明确理解为凭据已验证、授权已完成")
        .replace("施力、移动、卡点、落位的因果连续", "校准、收敛、稳定锁定属于同一连续状态变化")
        .replace("音色干净、不刺耳、没有污染感", "音色清洁精密、不刺耳、没有扫描或魔法污染")
        .replace("连续触发多次仍适合作为系统交互反馈", "偶尔触发时不拖沓，也不会被误认成成功铃声")
        .replace("与左侧干爽触感锚点属于同一声音家族", "与左侧清洁数字锚点属于同一声音家族");
    for stale in [
        "拨动开关至开启",
        "手指施力",
        "物体停靠",
        "干爽触感",
        "开关/拨杆",
    ] {
        if review_html.contains(stale) {
            return Err(format!("review brief replacement is incomplete: {stale}").into());
        }
    }

    fs::create_dir_all(&output)?;
    fs::write(output.join("candidate_01.wav"), candidate_wav)?;
    fs::write(
        output.join("anchor-data-sync-completed.wav"),
        accepted_anchor_bytes,
    )?;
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
        "research_basis": "BATCH64-clean-digital-credential-topology-repair-plan.md",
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
