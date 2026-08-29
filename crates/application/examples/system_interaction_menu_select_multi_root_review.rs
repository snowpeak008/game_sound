use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    PolymerDimpleMenuSelectRootRenderer, PorcelainPointMenuSelectRootRenderer,
    RasterLogicMenuSelectRootRenderer, SystemInteractionCandidatePipeline,
    SystemInteractionEventScoreV1, SystemInteractionRootAnchorReviewPackV1,
    SystemInteractionRootAnchorReviewTargetV1, SystemInteractionRootComparisonReviewPackV1,
    SystemInteractionScoreDrivenRendererPort,
};

const POLYMER_BINDING_ID: &str = "polymer_dimple_menu_item_selected_root_to_select_v1";
const PORCELAIN_BINDING_ID: &str = "porcelain_point_menu_item_selected_root_to_select_v1";
const RASTER_BINDING_ID: &str = "raster_logic_menu_item_selected_root_to_select_v1";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("absolute output directory is required")?;
    if !output.is_absolute() || output.exists() {
        return Err("output must be an absent absolute directory".into());
    }
    if output.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    }) {
        return Err("output path cannot contain parent or current-directory components".into());
    }
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .ok_or("workspace root unavailable")?
        .to_path_buf();
    let canonical_workspace = workspace.canonicalize()?;
    let mut existing_parent = output.parent().ok_or("output parent unavailable")?;
    while !existing_parent.exists() {
        existing_parent = existing_parent
            .parent()
            .ok_or("output has no existing ancestor")?;
    }
    if !existing_parent
        .canonicalize()?
        .starts_with(canonical_workspace)
    {
        return Err("output must remain inside the Timbre workspace".into());
    }

    let roots = [
        build_root(
            PolymerDimpleMenuSelectRootRenderer,
            include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.polymer-dimple-menu-item-selected-root.v1.json"
            ),
            POLYMER_BINDING_ID,
        )?,
        build_root(
            PorcelainPointMenuSelectRootRenderer,
            include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.porcelain-point-menu-item-selected-root.v1.json"
            ),
            PORCELAIN_BINDING_ID,
        )?,
        build_root(
            RasterLogicMenuSelectRootRenderer,
            include_str!(
                "../../../schemas/sfx/qualification/system-interaction-event-score.raster-logic-menu-item-selected-root.v1.json"
            ),
            RASTER_BINDING_ID,
        )?,
    ];
    let comparison = SystemInteractionRootComparisonReviewPackV1::build(roots)?;
    let manifest = comparison.manifest();
    let brief_bytes: [&[u8]; 3] = [
        include_bytes!(
            "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.polymer-dimple-menu-item-selected.v1.json"
        ),
        include_bytes!(
            "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.porcelain-point-menu-item-selected.v1.json"
        ),
        include_bytes!(
            "../../../schemas/sfx/qualification/system-interaction-root-anchor-brief.raster-logic-menu-item-selected.v1.json"
        ),
    ];

    fs::create_dir_all(output.join("root-packs"))?;
    for ((item, root_pack), brief) in manifest
        .items
        .iter()
        .zip(comparison.root_packs())
        .zip(brief_bytes)
    {
        let audio = comparison.read_audio(&manifest.package_sha256, &item.review_item_id)?;
        fs::write(output.join(&item.audio_file), audio)?;

        let root_dir = output.join("root-packs").join(&item.review_item_id);
        fs::create_dir_all(&root_dir)?;
        let root_manifest_bytes = serde_json::to_vec_pretty(root_pack.manifest())?;
        fs::write(
            root_dir.join("rust-review-pack-manifest.json"),
            &root_manifest_bytes,
        )?;
        fs::write(
            root_dir.join("machine-preflight-receipt.json"),
            serde_json::to_vec_pretty(root_pack.receipt())?,
        )?;
        fs::write(
            root_dir.join("candidate-event-score.json"),
            serde_json::to_vec_pretty(root_pack.score())?,
        )?;
        fs::write(root_dir.join("event-brief.json"), brief)?;
    }

    fs::write(
        output.join("review.html"),
        include_bytes!("../../../tools/sfx/system_interaction_root_comparison_review.html"),
    )?;
    fs::write(
        output.join("rust-review-pack-manifest.json"),
        serde_json::to_vec_pretty(manifest)?,
    )?;
    let public_manifest = json!({
        "schemaVersion": "1.0.0",
        "reviewContract": "system_interaction_root_comparison_v1",
        "purpose": "bounded_three_root_candidate_comparison",
        "contract": manifest.contract,
        "packageId": manifest.package_id,
        "packageSha256": manifest.package_sha256,
        "eventId": manifest.event_id,
        "catalogSlotId": manifest.catalog_slot_id,
        "productionReachable": false,
        "machinePreflightPassed": true,
        "causalPhaseLegibilityPassed": true,
        "causalRadiationPassed": true,
        "reviewPackAllowed": true,
        "referenceAudioIncluded": false,
        "rejectedReferenceUsed": false,
        "items": manifest.items,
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
            "status": "three_root_machine_approved_comparison_ready",
            "output": output,
            "packageId": manifest.package_id,
            "packageSha256": manifest.package_sha256,
            "eventId": manifest.event_id,
            "catalogSlotId": manifest.catalog_slot_id,
            "itemCount": manifest.items.len(),
            "productionReachable": false
        })
    );
    Ok(())
}

fn build_root<R>(
    renderer: R,
    score_json: &str,
    binding_id: &str,
) -> Result<SystemInteractionRootAnchorReviewPackV1, Box<dyn std::error::Error>>
where
    R: SystemInteractionScoreDrivenRendererPort,
{
    let score = SystemInteractionEventScoreV1::parse_json(score_json)?;
    let outcome = SystemInteractionCandidatePipeline::new(renderer).execute_root_anchor(&score)?;
    if !outcome.receipt().passed
        || !outcome.receipt().review_pack_allowed
        || !outcome.receipt().causal_phase_legibility_passed
        || !outcome.receipt().causal_radiation_passed
    {
        return Err(format!(
            "root anchor machine preflight blocked {}: {:?}",
            binding_id,
            outcome.receipt()
        )
        .into());
    }
    Ok(SystemInteractionRootAnchorReviewPackV1::build(
        SystemInteractionRootAnchorReviewTargetV1::registered_for(binding_id)?,
        outcome.into_review_candidate()?,
    )?)
}
