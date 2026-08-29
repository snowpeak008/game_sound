use std::{path::PathBuf, sync::Arc};

use timbre_application::{
    ModelRuntimeCapability, ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode,
    SfxProductionProviderAvailabilityV1, SfxProviderPlanningPort,
};
use timbre_infrastructure::{
    model_runtime::{ModelRuntimeResolution, ModelRuntimeResolutionSource, ModelRuntimeResolver},
    sfx_provider_adapter::{StableAudio3SfxPlanningAdapter, VerifiedSfxProviderPlanningAdapter},
};

const VALID_INTENT: &str =
    include_str!("../../../tests/fixtures/sfx/sfx-production-intent.valid.v1.json");
const MODEL_REVISION: &str = "ae12755283df9d62ca39a9b050a39a0b607b8c20";
const MODEL_ARTIFACT_SHA256: &str =
    "ed9cf1b6172f1a8c2921a9560c21109ff3239524563ced9dce6dcdef41e2f515";

#[derive(Clone)]
struct StaticResolver {
    resolution: Result<ModelRuntimeResolution, ModelRuntimeError>,
}

impl ModelRuntimeResolver for StaticResolver {
    fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        Err(ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackNotInstalled,
            "acestep-1.5-music",
            ModelRuntimeCapability::Music,
            "not used by this test",
        ))
    }

    fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        self.resolution.clone()
    }
}

fn valid_intent() -> timbre_application::SfxProductionIntentV1 {
    serde_json::from_str(VALID_INTENT).expect("valid production intent")
}

#[test]
fn production_profile_does_not_relabel_the_model_artifact_hash_as_a_manifest_hash() {
    let resolution = ModelRuntimeResolution {
        pack_id: "stable-audio-3-small-sfx".to_owned(),
        version: MODEL_REVISION.to_owned(),
        engine: "stable-audio-3".to_owned(),
        model_variant: Some("small-sfx".to_owned()),
        // This deliberately repeats the historical model payload hash. A fake resolver cannot
        // turn it into an approved ModelPack manifest identity.
        verified_pack_manifest_sha256: Some(MODEL_ARTIFACT_SHA256.to_owned()),
        capability: ModelRuntimeCapability::SoundEffects,
        mode: ModelRuntimeMode::Portable,
        source: ModelRuntimeResolutionSource::ExternalModelPack,
        python_executable: PathBuf::from(r"C:\private\token\python.exe"),
        worker_entrypoint: PathBuf::from(r"C:\private\token\worker.py"),
        source_root: None,
        model_root: PathBuf::from(r"C:\private\token\models"),
    };
    let adapter = StableAudio3SfxPlanningAdapter::new(Arc::new(StaticResolver {
        resolution: Ok(resolution),
    }))
    .expect("frozen provider profile");
    let error = adapter
        .plan_candidates(&valid_intent(), 2)
        .expect_err("production profile has no approved release manifest");
    assert_eq!(error.code, "SFX_PROVIDER_UNAVAILABLE");
    assert!(
        error
            .message
            .contains("no approved release ModelPack manifest")
    );
    assert!(!error.message.contains("C:\\private"));
    assert!(!error.message.contains("token"));
}

#[test]
fn verified_selector_projects_moss_as_unapproved_without_changing_the_public_port() {
    let resolution = ModelRuntimeResolution {
        pack_id: "stable-audio-3-small-sfx".to_owned(),
        version: "2.0.0".to_owned(),
        engine: "moss-soundeffect-v2".to_owned(),
        model_variant: None,
        verified_pack_manifest_sha256: Some("a".repeat(64)),
        capability: ModelRuntimeCapability::SoundEffects,
        mode: ModelRuntimeMode::Portable,
        source: ModelRuntimeResolutionSource::ExternalModelPack,
        python_executable: PathBuf::from(r"C:\private\moss\python.exe"),
        worker_entrypoint: PathBuf::from(r"C:\private\moss\worker.py"),
        source_root: None,
        model_root: PathBuf::from(r"C:\private\moss\models"),
    };
    let adapter = VerifiedSfxProviderPlanningAdapter::new(Arc::new(StaticResolver {
        resolution: Ok(resolution),
    }))
    .expect("verified selector");

    let overview = adapter.route_overview().expect("provider-neutral overview");
    assert_eq!(
        overview.availability,
        SfxProductionProviderAvailabilityV1::AvailableUnapproved
    );
    assert_eq!(overview.categories.len(), 7);
    assert!(
        overview
            .categories
            .iter()
            .all(|route| !route.qualification_granted)
    );
    assert_eq!(
        adapter
            .plan_candidates(&valid_intent(), 3)
            .expect_err("unapproved MOSS provider must not plan production")
            .code,
        "SFX_PROVIDER_MANIFEST_UNAPPROVED"
    );
}

#[test]
fn verified_selector_recognizes_medium_but_keeps_it_out_of_production() {
    let resolution = ModelRuntimeResolution {
        pack_id: "stable-audio-3-small-sfx".to_owned(),
        version: "3.0.0-medium-diagnostic".to_owned(),
        engine: "stable-audio-3".to_owned(),
        model_variant: Some("medium".to_owned()),
        verified_pack_manifest_sha256: Some("b".repeat(64)),
        capability: ModelRuntimeCapability::SoundEffects,
        mode: ModelRuntimeMode::Portable,
        source: ModelRuntimeResolutionSource::ExternalModelPack,
        python_executable: PathBuf::from(r"C:\private\medium\python.exe"),
        worker_entrypoint: PathBuf::from(r"C:\private\medium\worker.py"),
        source_root: None,
        model_root: PathBuf::from(r"C:\private\medium\models"),
    };
    let adapter = VerifiedSfxProviderPlanningAdapter::new(Arc::new(StaticResolver {
        resolution: Ok(resolution),
    }))
    .expect("verified selector");

    let overview = adapter.route_overview().expect("provider-neutral overview");
    assert_eq!(
        overview.availability,
        SfxProductionProviderAvailabilityV1::AvailableUnapproved
    );
    assert!(overview.human_review_required);
    assert!(!overview.qualification_granted);
    assert_eq!(
        adapter
            .plan_candidates(&valid_intent(), 2)
            .expect_err("Medium must remain diagnostic before qualification")
            .code,
        "SFX_PROVIDER_MANIFEST_UNAPPROVED"
    );
}

#[test]
fn resolver_failure_is_projected_without_private_paths() {
    let adapter = StableAudio3SfxPlanningAdapter::new(Arc::new(StaticResolver {
        resolution: Err(ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackInvalid,
            "stable-audio-3-small-sfx",
            ModelRuntimeCapability::SoundEffects,
            r"inspect C:\private\token\modelpack",
        )),
    }))
    .expect("profile");
    let error = adapter
        .plan_candidates(&valid_intent(), 2)
        .expect_err("resolver failure");
    assert_eq!(error.code, "SFX_PROVIDER_UNAVAILABLE");
    assert!(!error.message.contains("C:\\private"));
    assert!(!error.message.contains("token"));
}
