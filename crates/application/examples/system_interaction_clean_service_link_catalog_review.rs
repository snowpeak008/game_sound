use std::{env, fs, path::PathBuf};

use serde_json::json;
use timbre_application::{
    CleanDigitalServiceLinkCandidateRenderer, SystemInteractionActionEvidenceV1,
    SystemInteractionActionOntologyPolicyV1, SystemInteractionActionOntologyRecordV1,
    SystemInteractionCandidatePipeline, SystemInteractionCatalogCandidateReviewPackV1,
    SystemInteractionCatalogReviewTargetV1, SystemInteractionEventScoreV1,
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
        "../../../schemas/sfx/qualification/system-interaction-event-score.clean-digital-service-link-established.v1.json"
    ))?;
    let policy = SystemInteractionActionOntologyPolicyV1::parse_json(include_str!(
        "../../../schemas/sfx/qualification/system-interaction-action-ontology-policy.v1.json"
    ))?;
    let ontology = SystemInteractionActionOntologyRecordV1::parse_json(
        include_str!(
            "../../../schemas/sfx/qualification/system-interaction-action-ontology.clean-digital-service-link-established.v1.json"
        ),
        &policy,
    )?;
    let evidence = [
        include_str!(
            "../../../schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.product-behavior.v1.json"
        ),
        include_str!(
            "../../../schemas/sfx/qualification/evidence/system-interaction-action.clean-digital-service-link-established.scheduling-integration.v1.json"
        ),
    ]
    .into_iter()
    .map(SystemInteractionActionEvidenceV1::parse_json)
    .collect::<Result<Vec<_>, _>>()?;
    let outcome = SystemInteractionCandidatePipeline::new(CleanDigitalServiceLinkCandidateRenderer)
        .execute_with_action_ontology(&anchor, &candidate, &ontology, &policy, &evidence)?;
    if !outcome.receipt().passed
        || !outcome.receipt().review_pack_allowed
        || !outcome.receipt().causal_phase_legibility_passed
        || !outcome.receipt().causal_radiation_passed
    {
        return Err(format!(
            "machine preflight blocked service-link candidate: {:?}",
            outcome.receipt()
        )
        .into());
    }
    let target = SystemInteractionCatalogReviewTargetV1::registered(
        "clean_digital_service_link_established_to_connect_v1",
        "crystal_tech--balanced",
    )?;
    let pack = SystemInteractionCatalogCandidateReviewPackV1::build(
        target,
        outcome.into_review_candidate()?,
    )?;
    let rust_manifest = pack.manifest().clone();
    let item = rust_manifest
        .items
        .first()
        .ok_or("catalog review item missing")?;
    let candidate_wav = pack.read_audio(&rust_manifest.package_sha256, &item.slot_id)?;
    let anchor_wav_path = workspace.join(
        "outputs/sfx-batch52/theme-vocabulary-representative-v1/02-clean_digital-data_sync_completed.wav",
    );
    let anchor_wav = fs::read(anchor_wav_path)?;
    let anchor_wav_sha256 = "9cd341d9cbb4a56a679c5fe7cef6749299b26e27fe272bfe9fac66f190f062a2";

    fs::create_dir_all(&output)?;
    fs::write(output.join("candidate_01.wav"), candidate_wav)?;
    fs::write(output.join("anchor-data-sync-completed.wav"), anchor_wav)?;
    fs::write(
        output.join("review.html"),
        include_bytes!("../../../tools/sfx/system_interaction_catalog_candidate_review.html"),
    )?;
    fs::write(
        output.join("rust-review-pack-manifest.json"),
        serde_json::to_vec_pretty(&rust_manifest)?,
    )?;
    fs::write(
        output.join("machine-preflight-receipt.json"),
        serde_json::to_vec_pretty(pack.receipt())?,
    )?;
    fs::write(
        output.join("candidate-event-score.json"),
        serde_json::to_vec_pretty(pack.candidate_score())?,
    )?;
    let public_manifest = json!({
        "schemaVersion": "1.0.0",
        "reviewContract": "system_interaction_catalog_candidate_v1",
        "purpose": "bounded_catalog_cell_human_review",
        "packageId": rust_manifest.package_id,
        "packageSha256": rust_manifest.package_sha256,
        "themeId": rust_manifest.theme_id,
        "anchorEventId": rust_manifest.anchor_event_id,
        "catalogTarget": rust_manifest.catalog_target,
        "productionReachable": false,
        "machinePreflightPassed": true,
        "causalPhaseLegibilityPassed": true,
        "causalRadiationPassed": true,
        "reviewPackAllowed": true,
        "acceptedAnchorWavSha256": anchor_wav_sha256,
        "items": rust_manifest.items,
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
            "status": "catalog_machine_approved_review_pack_ready",
            "output": output,
            "packageId": public_manifest["packageId"],
            "catalogSlot": public_manifest["catalogTarget"]["slotId"],
            "candidateEventId": item.candidate_event_id,
            "candidateWavSha256": item.candidate_wav_sha256,
            "productionReachable": false
        })
    );
    Ok(())
}
