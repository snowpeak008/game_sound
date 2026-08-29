#![doc = "Tauri desktop composition root for Timbre."]

use std::{error::Error, sync::Arc, time::Duration};

use tauri::Manager;
use timbre_application::{
    AiProviderService, AppService, ArrangementCompiler, ExpertGenerationService, GenerationService,
    LocalAttemptIdentityGenerator, MusicArrangementPreSpawnAdmissionRegistry,
    MusicExecutionAdmissionService, MusicGenerationEntryService, MusicRouteOverviewService,
    NoExternalMusicArrangementDeliveryAdmission, PrepareAndSubmitMusicGeneration,
    SfxCandidateReviewService, SfxPostproductionService, SfxProductionEntryService,
    SystemInteractionCandidateDevelopmentService, SystemInteractionProductionRevisionService,
    SystemInteractionReviewedCandidateAssetService, SystemInteractionTemplateAssetService,
    SystemInteractionTemplateService, SystemMusicArrangementClock, SystemSfxReviewClock,
    SystemSystemInteractionAssetClock, WaveformService,
};
use timbre_infrastructure::ai_client::ReqwestPromptWriter;
use timbre_infrastructure::ai_provider_store::{AiProviderStore, ai_provider_path};
use timbre_infrastructure::arrangement_route_resolver::ModelPackArrangementRouteResolver;
use timbre_infrastructure::generation_engine::{
    PythonGenerationEngineAdapter, PythonGenerationEngineConfig,
};
use timbre_infrastructure::model_pack::ModelPackTrustCatalog;
use timbre_infrastructure::model_runtime::ModelRuntimeInspector;
use timbre_infrastructure::music_arrangement_dispatcher::GenerationServiceMusicArrangementDispatcher;
use timbre_infrastructure::project_document_store::{ProjectDocumentStore, project_document_path};
use timbre_infrastructure::reference_use_policy::{
    FilesystemReferenceUsePolicy, UnavailableReferenceRightsResolver,
};
use timbre_infrastructure::runtime::{RuntimeInstanceGuard, RuntimePaths};
use timbre_infrastructure::sfx_postproduction::{
    OfflineSfxCompositionRenderer, ResolvingSfxMasteringProcessor, SfxPostproductionArtifactReader,
};
use timbre_infrastructure::sfx_provider_adapter::VerifiedSfxProviderPlanningAdapter;
use timbre_infrastructure::sfx_technical_qa::SfxOfflineTechnicalQaAdapter;
use timbre_infrastructure::system_interaction_asset_store::FilesystemSystemInteractionAssetWriter;
use timbre_infrastructure::waveform::{CachedWavPeakReader, PcmWavPeakReader};

type AppState = timbre_ipc::AppState;

/// The concrete desktop services and the matching single-instance guard.
/// Production Tauri setup and portable smoke tests both use this composition
/// path so a test cannot accidentally validate a separate fake startup flow.
struct DesktopComposition {
    app_state: AppState,
    runtime_guard: RuntimeInstanceGuard,
}

/// Starts the local-only desktop application.
///
/// # Panics
///
/// Panics if the generation dispatcher or Tauri platform runtime cannot initialize.
pub fn run() {
    // No production catalog pin has been published yet. The explicit empty
    // catalog keeps a no-ModelPack installation runnable; signed release
    // composition can use `run_with_model_pack_trust_catalog` instead.
    run_with_model_pack_trust_catalog(ModelPackTrustCatalog::default());
}

/// Starts the desktop application with an injected immutable ModelPack trust catalog.
///
/// The catalog is intentionally an explicit composition dependency so a future
/// signed release can provide real pins without changing admission behavior.
///
/// # Panics
///
/// Panics if the generation dispatcher or Tauri platform runtime cannot initialize.
pub fn run_with_model_pack_trust_catalog(model_pack_trust_catalog: ModelPackTrustCatalog) {
    tauri::Builder::default()
        .setup(move |app| {
            let runtime_paths = RuntimePaths::resolve(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."),
            )
            .expect("failed to resolve the Timbre runtime directories");
            let composition = compose_production_app_state(runtime_paths, model_pack_trust_catalog)
                .expect("failed to compose the Timbre desktop services");
            app.manage(composition.app_state);
            app.manage(composition.runtime_guard);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            timbre_ipc::commands::get_app_info,
            timbre_ipc::commands::get_model_runtime_overview,
            timbre_ipc::commands::get_music_route_overview,
            timbre_ipc::commands::list_ai_providers,
            timbre_ipc::commands::add_ai_provider,
            timbre_ipc::commands::update_ai_provider,
            timbre_ipc::commands::remove_ai_provider,
            timbre_ipc::commands::set_default_ai_provider,
            timbre_ipc::commands::test_prompt_provider,
            timbre_ipc::commands::preview_music_arrangement_v2,
            timbre_ipc::commands::submit_music_v2,
            timbre_ipc::commands::submit_expert_music_v2,
            timbre_ipc::commands::list_music_candidates_v2,
            timbre_ipc::commands::submit_sfx_production,
            timbre_ipc::commands::get_sfx_production_route_overview,
            timbre_ipc::commands::get_sfx_stage_a_preparation,
            timbre_ipc::commands::resolve_system_interaction_template,
            timbre_ipc::commands::render_system_interaction_template_audio,
            timbre_ipc::commands::save_system_interaction_template_asset,
            timbre_ipc::commands::get_system_interaction_candidate_development_overview,
            timbre_ipc::commands::prepare_system_interaction_candidate_review,
            timbre_ipc::commands::get_system_interaction_candidate_review_audio,
            timbre_ipc::commands::submit_system_interaction_candidate_human_review,
            timbre_ipc::commands::build_system_interaction_production_registry_revision_proposal,
            timbre_ipc::commands::get_job,
            timbre_ipc::commands::list_jobs,
            timbre_ipc::commands::get_project_overview,
            timbre_ipc::commands::cancel_job,
            timbre_ipc::commands::get_waveform_peaks,
            timbre_ipc::commands::list_sfx_review_batches,
            timbre_ipc::commands::get_sfx_review_batch,
            timbre_ipc::commands::sync_sfx_review_batch,
            timbre_ipc::commands::get_sfx_blind_review_package,
            timbre_ipc::commands::get_sfx_review_audio,
            timbre_ipc::commands::submit_sfx_human_review,
            timbre_ipc::commands::get_sfx_postproduction,
            timbre_ipc::commands::get_sfx_mastering_variant_audio,
            timbre_ipc::commands::derive_sfx_layer_request,
            timbre_ipc::commands::create_sfx_composition,
            timbre_ipc::commands::create_sfx_mastering_variant,
            timbre_ipc::commands::build_sfx_mastering_comparison_set,
            timbre_ipc::commands::submit_sfx_human_promotion,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the Timbre desktop application");
}

/// Composes the exact services installed by the Tauri setup callback.
///
/// The construction remains lazy with respect to model files: it creates the
/// shared inspector and generation dispatcher, but does not inspect a specific
/// ModelPack, launch a Python worker, reserve GPU resources, or contact a
/// Prompt Writer.
fn compose_production_app_state(
    runtime_paths: RuntimePaths,
    model_pack_trust_catalog: ModelPackTrustCatalog,
) -> Result<DesktopComposition, Box<dyn Error>> {
    let runtime_guard = RuntimeInstanceGuard::acquire(runtime_paths.data_directory())?;
    let data_directory = runtime_paths.data_directory().to_owned();
    let output_directory = data_directory.join("generated");
    std::fs::create_dir_all(&output_directory)?;
    let model_runtime = Arc::new(ModelRuntimeInspector::new(
        runtime_paths.clone(),
        model_pack_trust_catalog,
    ));
    let engine = Arc::new(PythonGenerationEngineAdapter::new(
        PythonGenerationEngineConfig::from_runtime_directory(runtime_paths.runtime_directory()),
        model_runtime.clone(),
    ));
    let project_store = Arc::new(ProjectDocumentStore::new(project_document_path(
        &data_directory,
    )));
    let ai_provider_service = AiProviderService::new(Arc::new(AiProviderStore::new(
        ai_provider_path(&data_directory),
    )));
    let pre_spawn_registry = Arc::new(MusicArrangementPreSpawnAdmissionRegistry::default());
    let generation_service = GenerationService::new_with_music_arrangement_pre_spawn(
        engine,
        output_directory.clone(),
        project_store.clone(),
        model_runtime.clone(),
        pre_spawn_registry.clone(),
    )?;
    let sfx_planner = Arc::new(
        VerifiedSfxProviderPlanningAdapter::new(model_runtime.clone()).map_err(|error| {
            std::io::Error::other(format!(
                "compose SFX production planner ({}): {}",
                error.code, error.message
            ))
        })?,
    );
    let sfx_production_entry_service =
        SfxProductionEntryService::new(generation_service.clone(), sfx_planner);
    let ai_client = Arc::new(ReqwestPromptWriter::new()?);
    let expert_generation_service = ExpertGenerationService::new(ai_client);
    let (sfx_technical_qa, sfx_technical_qa_policy) =
        SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&output_directory)?;
    let sfx_technical_qa = Arc::new(sfx_technical_qa);
    let sfx_candidate_review_service = SfxCandidateReviewService::new(
        generation_service.clone(),
        project_store.clone(),
        sfx_technical_qa.clone(),
        sfx_technical_qa.clone(),
        sfx_technical_qa_policy,
        Arc::new(SystemSfxReviewClock),
    )?;
    sfx_candidate_review_service.list_batches()?;
    let postproduction_output = output_directory.join("postproduction");
    let composition_renderer = Arc::new(OfflineSfxCompositionRenderer::new(
        &output_directory,
        &postproduction_output,
    )?);
    let postproduction_artifact_reader =
        Arc::new(SfxPostproductionArtifactReader::new(&output_directory)?);
    let mut sfx_postproduction_service = SfxPostproductionService::new(
        Arc::new(sfx_candidate_review_service.clone()),
        project_store.clone(),
        Arc::new(SystemSfxReviewClock),
    )
    .with_composition_renderer(composition_renderer)
    .with_artifact_reader(postproduction_artifact_reader);
    let postprocess_script = runtime_paths
        .runtime_directory()
        .join("workers")
        .join("sfx")
        .join("postprocess.py");
    if postprocess_script.is_file() {
        let mastering_processor = Arc::new(ResolvingSfxMasteringProcessor::new(
            model_runtime.clone(),
            postprocess_script,
            &output_directory,
            &postproduction_output,
            Duration::from_secs(120),
        )?);
        sfx_postproduction_service =
            sfx_postproduction_service.with_mastering_processor(mastering_processor);
    }
    let route_resolver = Arc::new(ModelPackArrangementRouteResolver::new(
        model_runtime.clone(),
    ));
    let execution_admission = Arc::new(MusicExecutionAdmissionService::new(
        route_resolver.clone(),
        Arc::new(FilesystemReferenceUsePolicy::new(
            data_directory.clone(),
            Arc::new(UnavailableReferenceRightsResolver),
        )),
    ));
    let music_route_overview = Arc::new(MusicRouteOverviewService::new(route_resolver));
    let music_prepare_and_submit = PrepareAndSubmitMusicGeneration::new(
        project_store.clone(),
        ArrangementCompiler::default(),
        Arc::new(LocalAttemptIdentityGenerator::default()),
        Arc::new(SystemMusicArrangementClock),
        execution_admission,
        Arc::new(GenerationServiceMusicArrangementDispatcher::new(
            generation_service.clone(),
        )),
    );
    pre_spawn_registry
        .install(Arc::new(music_prepare_and_submit.clone()))
        .map_err(|error| format!("install music pre-spawn admission: {}", error.guidance()))?;
    let music_generation_entry_service = MusicGenerationEntryService::new(
        ArrangementCompiler::default(),
        music_prepare_and_submit,
        model_runtime.clone(),
        ai_provider_service.clone(),
        expert_generation_service.clone(),
        Arc::new(NoExternalMusicArrangementDeliveryAdmission),
    );
    let waveform_service = WaveformService::new(Arc::new(CachedWavPeakReader::new(
        Arc::new(PcmWavPeakReader),
        data_directory.join("cache").join("peaks"),
    )));
    let system_interaction_asset_writer = Arc::new(FilesystemSystemInteractionAssetWriter::new(
        &data_directory,
    )?);
    let system_interaction_asset_registrar = Arc::new(generation_service.clone());
    let system_interaction_asset_clock = Arc::new(SystemSystemInteractionAssetClock);
    let system_interaction_template_asset_service = SystemInteractionTemplateAssetService::new(
        SystemInteractionTemplateService::new(),
        system_interaction_asset_writer.clone(),
        system_interaction_asset_registrar.clone(),
        system_interaction_asset_clock.clone(),
    );
    let system_interaction_production_revision_service =
        SystemInteractionProductionRevisionService::new(
            project_store,
            system_interaction_asset_writer.clone(),
        );
    let system_interaction_candidate_development_service =
        SystemInteractionCandidateDevelopmentService::new(
            SystemInteractionReviewedCandidateAssetService::new(
                system_interaction_asset_writer,
                system_interaction_asset_registrar,
                system_interaction_asset_clock,
            ),
        );
    Ok(DesktopComposition {
        app_state: AppState::new(
            AppService::new(),
            ai_provider_service,
            expert_generation_service,
            music_generation_entry_service,
            generation_service,
            sfx_production_entry_service,
            sfx_candidate_review_service,
            waveform_service,
            model_runtime,
            music_route_overview,
        )
        .with_system_interaction_template_asset_service(system_interaction_template_asset_service)
        .with_system_interaction_candidate_development_service(
            system_interaction_candidate_development_service,
        )
        .with_system_interaction_production_revision_service(
            system_interaction_production_revision_service,
        )
        .with_sfx_postproduction_service(sfx_postproduction_service),
        runtime_guard,
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        io::ErrorKind,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
        thread,
        time::Duration,
    };

    use timbre_application::{
        ModelPackRuntimeStatus, ModelRuntimeCapability, ModelRuntimeErrorCode, ModelRuntimeMode,
        MusicGenerationParams, SystemInteractionEventId, SystemInteractionStandardTemplateV1,
        SystemInteractionTemplateMode, SystemInteractionTemplateRequestV1,
    };
    use timbre_infrastructure::runtime::RuntimePaths;

    use super::compose_production_app_state;

    static PORTABLE_COMPOSITION_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn production_desktop_composition_starts_portable_without_modelpacks() {
        let root = claim_portable_test_root();
        let portable_root = root.join("portable");
        fs::create_dir_all(portable_root.join("runtime")).expect("portable runtime directory");
        fs::create_dir_all(portable_root.join("workers")).expect("portable workers directory");
        fs::create_dir_all(portable_root.join("modelpacks")).expect("portable ModelPack directory");
        let executable = portable_root.join("Timbre.exe");
        fs::write(&executable, b"portable desktop fixture").expect("portable executable");
        let runtime_paths = RuntimePaths::resolve_with_explicit_inputs(
            &root.join("missing-source-checkout"),
            Some(&executable),
            None,
            None,
        )
        .expect("portable paths without a source checkout");
        let data_directory = runtime_paths.data_directory().to_owned();
        let composition = compose_production_app_state(runtime_paths, BTreeMap::new())
            .expect("desktop composition without ModelPacks");

        let overview = composition
            .app_state
            .model_runtime()
            .get_model_runtime_overview()
            .expect("read-only portable overview");
        assert_eq!(overview.mode, ModelRuntimeMode::Portable);
        assert!(!overview.music_ready);
        assert!(!overview.sound_effects_ready);
        assert!(
            overview
                .packs
                .iter()
                .all(|pack| { pack.status == ModelPackRuntimeStatus::Missing })
        );
        let routes = composition
            .app_state
            .music_route_overview()
            .get_music_route_overview();
        assert_eq!(routes.public_expert_candidate_profiles.len(), 7);
        assert!(routes.public_expert_candidate_profiles.iter().all(|entry| {
            !entry.status.is_ready()
                && entry.lm_thinking
                && entry.visibility == timbre_application::MusicRouteOverviewVisibilityV1::Public
        }));

        let error = composition
            .app_state
            .generation_service()
            .generate_music(MusicGenerationParams {
                prompt: "portable fixture admission".to_owned(),
                instrumental: true,
                ..MusicGenerationParams::default()
            })
            .expect_err("empty portable ModelPack root must block before queueing");
        assert_eq!(error.stable_code(), "MODELPACK_NOT_INSTALLED");
        assert!(
            composition
                .app_state
                .generation_service()
                .list_jobs()
                .is_empty()
        );
        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Missing
        );
        assert_eq!(
            ModelRuntimeErrorCode::ModelPackNotInstalled.stable_code(),
            error.stable_code()
        );

        let asset_receipt = composition
            .app_state
            .system_interaction_template_asset_service()
            .expect("managed system interaction asset service")
            .save(&SystemInteractionTemplateRequestV1 {
                schema_version: "1.0.0".to_owned(),
                request_id: "portable-select-asset-001".to_owned(),
                mode: SystemInteractionTemplateMode::Standard,
                standard: Some(SystemInteractionStandardTemplateV1 {
                    event_id: SystemInteractionEventId::Select,
                    style_id: "neutral_clear--balanced".to_owned(),
                }),
                custom: None,
            })
            .expect("save reviewed system interaction asset");
        assert!(!asset_receipt.idempotent_replay);
        assert!(
            data_directory
                .join("generated")
                .join("system-interaction")
                .is_dir()
        );
        let project_overview = composition
            .app_state
            .generation_service()
            .get_project_overview();
        assert_eq!(project_overview.revision, asset_receipt.project_revision);
        assert!(
            project_overview
                .generated_assets
                .iter()
                .any(|asset| { asset.asset_id.as_str() == asset_receipt.asset_id })
        );

        drop(composition);
        cleanup_owned_root(&root);
    }

    fn claim_portable_test_root() -> PathBuf {
        for _ in 0..10_000 {
            let candidate = std::env::temp_dir().join(format!(
                "timbre-desktop-portable-composition-{}-{}",
                std::process::id(),
                PORTABLE_COMPOSITION_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed),
            ));
            match fs::create_dir(&candidate) {
                Ok(()) => return candidate,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!(
                    "atomically claim desktop portable fixture {}: {error}",
                    candidate.display()
                ),
            }
        }
        panic!("exhausted desktop portable fixture candidates");
    }

    fn cleanup_owned_root(root: &Path) {
        let mut last_error = None;
        for _ in 0..100 {
            match fs::remove_dir_all(root) {
                Ok(()) => return,
                Err(error) if error.kind() == ErrorKind::NotFound => return,
                Err(error) => {
                    last_error = Some(error);
                    thread::sleep(Duration::from_millis(10));
                }
            }
        }
        panic!(
            "remove owned desktop portable fixture {} after services stop: {}",
            root.display(),
            last_error.expect("cleanup loop records the last error")
        );
    }
}
