use std::{env, fs, path::PathBuf};

use serde_json::{Value, json};
use timbre_application::{
    SystemInteractionAtomicActionCandidateRenderer, SystemInteractionCandidatePipeline,
    SystemInteractionCandidateReviewPackV1, SystemInteractionEventId,
    SystemInteractionEventScoreV1, SystemInteractionMachineApprovedReviewCandidateV1,
    SystemInteractionProductionCellTargetV1, canonical_sha256,
};

struct CandidateSpec {
    order: u8,
    action_id: &'static str,
    theme_id: &'static str,
    meaning: &'static str,
    score_json: &'static str,
}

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
    if !output.starts_with(&workspace) {
        return Err("output must remain inside the Timbre workspace".into());
    }

    let clean_anchor = score(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.anchor.v1.json"
    ))?;
    let dry_anchor = score(include_str!(
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-anchor.v1.json"
    ))?;
    let specs = [
        CandidateSpec {
            order: 1,
            action_id: "data_register",
            theme_id: "clean_digital",
            meaning: "一个离散数据单元被清晰登记；短促明确，不像警报、扫描或成功铃声。",
            score_json: include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-data-register.v1.json"
            ),
        },
        CandidateSpec {
            order: 2,
            action_id: "checksum_settle",
            theme_id: "clean_digital",
            meaning: "一次数字校验已经完成并稳定落定；是收束，不是施法、飞行或新的第二件事。",
            score_json: include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-checksum-settle.v1.json"
            ),
        },
        CandidateSpec {
            order: 3,
            action_id: "muted_contact",
            theme_id: "dry_tactile",
            meaning: "一个带轻微质量的物体接触柔顺槽面、发生压缩并阻尼停稳；不是掉落或孤立撞击。",
            score_json: include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-muted-contact.v1.json"
            ),
        },
        CandidateSpec {
            order: 4,
            action_id: "latch_commit",
            theme_id: "dry_tactile",
            meaning: "小型聚合物闩锁经历短预行程、越过卡点并一次就位；不得像摇晃、散落或两次动作。",
            score_json: include_str!(
                "../../../tests/fixtures/sfx/system-interaction-event-score.atomic-latch-commit.v1.json"
            ),
        },
    ];

    let mut clean = Vec::new();
    let mut dry = Vec::new();
    let mut receipts = Vec::new();
    let mut scores = Vec::new();
    for spec in &specs {
        let candidate = score(spec.score_json)?;
        let anchor = if spec.theme_id == "clean_digital" {
            &clean_anchor
        } else {
            &dry_anchor
        };
        let outcome =
            SystemInteractionCandidatePipeline::new(SystemInteractionAtomicActionCandidateRenderer)
                .execute(anchor, &candidate)?;
        if !outcome.receipt().passed
            || !outcome.receipt().review_pack_allowed
            || !outcome.receipt().causal_phase_legibility_passed
            || !outcome.receipt().causal_radiation_passed
        {
            return Err(format!(
                "machine preflight blocked {}: {:?}",
                spec.action_id,
                outcome.receipt()
            )
            .into());
        }
        receipts.push(outcome.receipt().clone());
        scores.push(candidate);
        if spec.theme_id == "clean_digital" {
            clean.push(outcome.into_review_candidate()?);
        } else {
            dry.push(outcome.into_review_candidate()?);
        }
    }

    let clean_pack = build_pack(
        SystemInteractionEventId::Confirm,
        "crystal_tech--balanced",
        clean,
    )?;
    let dry_pack = build_pack(
        SystemInteractionEventId::ToggleOn,
        "mechanical_tactile--balanced",
        dry,
    )?;
    fs::create_dir_all(output.join("audits"))?;
    fs::create_dir_all(output.join("scores"))?;
    fs::create_dir_all(output.join("rust-review-packs"))?;

    let mut public_items = Vec::new();
    for (spec, receipt, candidate_score) in specs
        .iter()
        .zip(&receipts)
        .zip(&scores)
        .map(|((spec, receipt), score)| (spec, receipt, score))
    {
        let pack = if spec.theme_id == "clean_digital" {
            &clean_pack
        } else {
            &dry_pack
        };
        let item = pack
            .manifest()
            .items
            .iter()
            .find(|item| item.candidate_event_id == spec.action_id)
            .ok_or("candidate missing from Rust review pack")?;
        let wav_bytes = pack.read_audio(&pack.manifest().package_sha256, &item.slot_id)?;
        let wav_name = format!("{:02}-{}.wav", spec.order, spec.action_id.replace('_', "-"));
        let receipt_name = format!("audits/{}.machine-preflight.json", spec.action_id);
        let score_name = format!("scores/{}.event-score.json", spec.action_id);
        fs::write(output.join(&wav_name), wav_bytes)?;
        fs::write(
            output.join(&receipt_name),
            serde_json::to_vec_pretty(receipt)?,
        )?;
        fs::write(
            output.join(&score_name),
            serde_json::to_vec_pretty(candidate_score)?,
        )?;
        public_items.push(json!({
            "order": spec.order,
            "actionId": spec.action_id,
            "themeId": spec.theme_id,
            "meaning": spec.meaning,
            "anchorEventId": receipt.anchor_event_id,
            "candidateEventId": receipt.candidate_event_id,
            "eventScore": repo_path(&output.join(&score_name), &workspace)?,
            "eventScoreSha256": receipt.candidate_score_sha256,
            "candidateWav": repo_path(&output.join(&wav_name), &workspace)?,
            "candidateWavSha256": receipt.candidate_wav_sha256,
            "machinePreflightReceipt": repo_path(&output.join(&receipt_name), &workspace)?,
            "machinePreflightReceiptSha256": canonical_sha256(receipt)?,
            "rustReviewPackSha256": pack.manifest().package_sha256,
            "independentRender": true,
            "sourceWavSlicingUsed": false,
        }));
    }

    fs::write(
        output.join("rust-review-packs/clean-digital.json"),
        serde_json::to_vec_pretty(clean_pack.manifest())?,
    )?;
    fs::write(
        output.join("rust-review-packs/dry-tactile.json"),
        serde_json::to_vec_pretty(dry_pack.manifest())?,
    )?;

    let content = json!({
        "contract": "timbre_system_interaction_atomic_action_candidate_review_pack_v1",
        "supersedesPackageId": "system_interaction_atomic_action_review_batch65_v1",
        "status": "pending_human_atomic_review",
        "productionReachable": false,
        "combinationAuthorizationGranted": false,
        "validatedLibraryWriteAuthorized": false,
        "engineSourceSha256": SystemInteractionAtomicActionCandidateRenderer::source_sha256(),
        "rustReviewPacks": [
            {
                "themeId": "clean_digital",
                "packageId": clean_pack.manifest().package_id,
                "packageSha256": clean_pack.manifest().package_sha256,
                "manifest": repo_path(&output.join("rust-review-packs/clean-digital.json"), &workspace)?,
            },
            {
                "themeId": "dry_tactile",
                "packageId": dry_pack.manifest().package_id,
                "packageSha256": dry_pack.manifest().package_sha256,
                "manifest": repo_path(&output.join("rust-review-packs/dry-tactile.json"), &workspace)?,
            }
        ],
        "items": public_items,
    });
    let content_sha256 = canonical_sha256(&content)?;
    let package_id = format!(
        "system_interaction_atomic_candidate_{}",
        &content_sha256[..16]
    );
    let mut public = content
        .as_object()
        .cloned()
        .ok_or("review pack content must be an object")?;
    public.insert("packageId".to_owned(), Value::String(package_id.clone()));
    public.insert(
        "contentSha256".to_owned(),
        Value::String(content_sha256.clone()),
    );
    let public_bytes = serde_json::to_vec_pretty(&public)?;
    fs::write(output.join("review-pack.json"), &public_bytes)?;
    fs::write(output.join("review-manifest.json"), public_bytes)?;
    fs::write(
        output.join("review.html"),
        include_bytes!("../../../tools/sfx/system_interaction_atomic_action_candidate_review.html"),
    )?;
    println!(
        "{}",
        json!({
            "status": "machine_approved_atomic_action_review_ready",
            "output": output,
            "packageId": package_id,
            "contentSha256": content_sha256,
            "itemCount": 4,
            "productionReachable": false,
        })
    );
    Ok(())
}

fn score(json: &str) -> Result<SystemInteractionEventScoreV1, Box<dyn std::error::Error>> {
    Ok(SystemInteractionEventScoreV1::parse_json(json)?)
}

fn build_pack(
    event_id: SystemInteractionEventId,
    style_id: &str,
    candidates: Vec<SystemInteractionMachineApprovedReviewCandidateV1>,
) -> Result<SystemInteractionCandidateReviewPackV1, Box<dyn std::error::Error>> {
    Ok(SystemInteractionCandidateReviewPackV1::build(
        SystemInteractionProductionCellTargetV1 {
            event_id,
            style_id: style_id.to_owned(),
        },
        candidates,
    )?)
}

fn repo_path(path: &std::path::Path, workspace: &std::path::Path) -> Result<String, &'static str> {
    Ok(path
        .strip_prefix(workspace)
        .map_err(|_| "review artifact escaped workspace")?
        .to_string_lossy()
        .replace('\\', "/"))
}
