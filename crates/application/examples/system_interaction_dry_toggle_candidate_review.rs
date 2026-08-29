use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    DryTactileToggleCandidateRenderer, SystemInteractionCandidatePipeline,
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
        "../../../tests/fixtures/sfx/system-interaction-event-score.dry-toggle-candidate.v1.json"
    ))?;
    let outcome = SystemInteractionCandidatePipeline::new(DryTactileToggleCandidateRenderer)
        .execute(&anchor, &candidate)?;
    if !outcome.receipt().passed || !outcome.receipt().review_pack_allowed {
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

    fs::create_dir_all(&output)?;
    fs::write(output.join("candidate_01.wav"), candidate_wav)?;
    fs::write(output.join("anchor-item-docked.wav"), accepted_anchor_bytes)?;
    fs::write(
        output.join("review.html"),
        include_bytes!("../../../tools/sfx/system_interaction_candidate_review.html"),
    )?;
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
        "review_pack_allowed": true,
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
            "productionReachable": false,
        })
    );
    Ok(())
}
