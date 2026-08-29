use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    ChipRetroMenuSelectRootRenderer, SystemInteractionCandidatePipeline,
    SystemInteractionEventScoreV1, SystemInteractionRootAnchorReviewPackV1,
    SystemInteractionRootAnchorReviewTargetV1,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    let score = SystemInteractionEventScoreV1::parse_json(include_str!(
        "../../../schemas/sfx/qualification/system-interaction-event-score.chip-retro-menu-item-selected-root.v1.json"
    ))?;
    let outcome = SystemInteractionCandidatePipeline::new(ChipRetroMenuSelectRootRenderer)
        .execute_root_anchor(&score)?;
    if !outcome.receipt().passed
        || !outcome.receipt().review_pack_allowed
        || !outcome.receipt().causal_phase_legibility_passed
        || !outcome.receipt().causal_radiation_passed
    {
        return Err(format!(
            "root anchor machine preflight blocked: {:?}",
            outcome.receipt()
        )
        .into());
    }
    let pack = SystemInteractionRootAnchorReviewPackV1::build(
        SystemInteractionRootAnchorReviewTargetV1::registered()?,
        outcome.into_review_candidate()?,
    )?;
    let manifest = pack.manifest().clone();
    let wav = pack.read_audio(&manifest.package_sha256, &manifest.item.slot_id)?;

    fs::create_dir_all(&output)?;
    fs::write(output.join("candidate_01.wav"), wav)?;
    fs::write(
        output.join("review.html"),
        include_bytes!("../../../tools/sfx/system_interaction_root_anchor_review.html"),
    )?;
    fs::write(
        output.join("rust-review-pack-manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    fs::write(
        output.join("machine-preflight-receipt.json"),
        serde_json::to_vec_pretty(pack.receipt())?,
    )?;
    fs::write(
        output.join("candidate-event-score.json"),
        serde_json::to_vec_pretty(pack.score())?,
    )?;
    fs::write(
        output.join("event-brief.json"),
        include_bytes!(
            "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.chip-retro-menu-item-selected.v1.json"
        ),
    )?;
    let public_manifest = json!({
        "schemaVersion": "1.0.0",
        "reviewContract": "system_interaction_root_anchor_v1",
        "purpose": "bounded_new_theme_root_anchor_human_review",
        "packageId": manifest.package_id,
        "packageSha256": manifest.package_sha256,
        "rootTarget": manifest.root_target,
        "productionReachable": false,
        "machinePreflightPassed": true,
        "causalPhaseLegibilityPassed": true,
        "causalRadiationPassed": true,
        "reviewPackAllowed": true,
        "referenceAudioIncluded": false,
        "rejectedReferenceUsed": false,
        "item": manifest.item,
        "humanReviewComplete": false,
        "productionQualificationGranted": false
    });
    fs::write(
        output.join("review-manifest.json"),
        serde_json::to_vec_pretty(&public_manifest)?,
    )?;
    println!(
        "{}",
        json!({
            "status": "root_anchor_machine_approved_review_pack_ready",
            "output": output,
            "packageId": public_manifest["packageId"],
            "themeId": public_manifest["rootTarget"]["themeId"],
            "catalogSlot": public_manifest["rootTarget"]["slotId"],
            "eventId": public_manifest["item"]["eventId"],
            "wavSha256": public_manifest["item"]["wavSha256"],
            "productionReachable": false
        })
    );
    Ok(())
}
