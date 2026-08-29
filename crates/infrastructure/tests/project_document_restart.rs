use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use timbre_application::{
    ArrangementCompiler, ArrangementRouteAssessmentV1, ArrangementRouteComponentV1,
    ArrangementRouteDependencySnapshotV1, ArrangementRouteRequestV1, ArrangementRouteResolverPort,
    DensityProfileId, EngineGenerationInput, EngineProgress, GenerationCancelToken,
    GenerationEngineError, GenerationEnginePort, GenerationEngineRequest, GenerationEngineResult,
    GenerationService, InternalMusicSubmissionV1, JobStatus, LocalAttemptIdentity,
    LocalAttemptIdentityPort, MUSIC_ARRANGEMENT_EXTENSION_KEY, ModelRuntimeError,
    MusicArrangementClockPort, MusicArrangementDispatchError, MusicArrangementDispatchReceiptV1,
    MusicArrangementDispatchStatusV1, MusicArrangementDispatcherPort, MusicArrangementError,
    MusicExecutionAdmissionPort, MusicExecutionAdmissionService, MusicGenerationRequestV2,
    PrepareAndSubmitMusicGeneration, ProductMode, ProjectDocumentStoreCasOutcome,
    ProjectDocumentStorePort, QualityPolicy, ReferenceScope, ReferenceUse, RenderScope,
    SfxGenerationParams, StyleProfileId, UnavailableReferenceUsePolicy, ValidatedProjectDocument,
    VocalDelivery, VocalForegroundPriority, VocalPerformance, VocalPresence,
};
use timbre_domain::ExtensionValue;
use timbre_infrastructure::project_document_store::ProjectDocumentStore;

static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Explicit test-only route authority. Existing restart/outbox tests exercise the normal
/// admission port; the verified LM fact is declared here rather than inferred from a fixture
/// path or production ModelPack state.
struct TestRouteResolver;

impl ArrangementRouteResolverPort for TestRouteResolver {
    fn resolve_current(
        &self,
        request: &ArrangementRouteRequestV1,
    ) -> Result<ArrangementRouteAssessmentV1, ModelRuntimeError> {
        let dependencies = ArrangementRouteDependencySnapshotV1::new(
            "test-arrangement-pack",
            "1.0.0",
            "a".repeat(64),
            [
                ArrangementRouteComponentV1::AceSingleMixRuntime,
                ArrangementRouteComponentV1::AceLm17B,
            ],
        )
        .expect("test dependency closure");
        Ok(timbre_application::resolve_arrangement_route_v1(
            request,
            &dependencies,
        ))
    }
}

fn test_execution_admission() -> Arc<dyn MusicExecutionAdmissionPort> {
    Arc::new(MusicExecutionAdmissionService::new(
        Arc::new(TestRouteResolver),
        Arc::new(UnavailableReferenceUsePolicy),
    ))
}

struct ImmediateEngine;

struct ArrangementDispatcher {
    calls: AtomicU64,
    fail_next: std::sync::atomic::AtomicBool,
    accepted: Mutex<BTreeMap<String, (String, MusicArrangementDispatchReceiptV1)>>,
}

impl Default for ArrangementDispatcher {
    fn default() -> Self {
        Self {
            calls: AtomicU64::new(0),
            fail_next: std::sync::atomic::AtomicBool::new(false),
            accepted: Mutex::new(BTreeMap::new()),
        }
    }
}

impl MusicArrangementDispatcherPort for ArrangementDispatcher {
    fn ensure_enqueued(
        &self,
        submission: &InternalMusicSubmissionV1,
        submission_fingerprint_sha256: &str,
    ) -> Result<MusicArrangementDispatchReceiptV1, MusicArrangementDispatchError> {
        if self.fail_next.swap(false, Ordering::SeqCst) {
            return Err(MusicArrangementDispatchError::new(
                "injected dispatcher outage",
            ));
        }
        let mut accepted = self
            .accepted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((fingerprint, receipt)) = accepted.get(submission.submission_id()) {
            if fingerprint != submission_fingerprint_sha256 {
                return Err(
                    MusicArrangementDispatchError::identity_fingerprint_conflict(
                        "submission id fingerprint conflict",
                    ),
                );
            }
            return Ok(receipt.clone());
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        let receipt = MusicArrangementDispatchReceiptV1::new(
            submission.submission_id(),
            submission_fingerprint_sha256,
            format!("music-job-{}", submission.submission_id()),
        )?;
        accepted.insert(
            submission.submission_id().to_owned(),
            (submission_fingerprint_sha256.to_owned(), receipt.clone()),
        );
        Ok(receipt)
    }
}

struct ArrangementIdentity;

impl LocalAttemptIdentityPort for ArrangementIdentity {
    fn allocate(
        &self,
        _request: &MusicGenerationRequestV2,
        attempt_number: u64,
    ) -> Result<LocalAttemptIdentity, MusicArrangementError> {
        Ok(LocalAttemptIdentity {
            attempt_id: format!("music-attempt-{attempt_number:016x}"),
            attempt_number,
            candidate_id: format!("music-candidate-{attempt_number:016x}"),
            seed: attempt_number,
        })
    }
}

struct ArrangementClock;

impl MusicArrangementClockPort for ArrangementClock {
    fn now_rfc3339(&self) -> String {
        "2026-08-10T00:00:00.000Z".to_owned()
    }
}

impl GenerationEnginePort for ImmediateEngine {
    fn run(
        &self,
        request: GenerationEngineRequest,
        progress: &mut dyn FnMut(EngineProgress),
        _cancel_token: &GenerationCancelToken,
    ) -> Result<GenerationEngineResult, GenerationEngineError> {
        progress(EngineProgress {
            fraction: 0.5,
            stage: "generating".to_owned(),
        });
        let engine = match request.input {
            EngineGenerationInput::Music(_) => "acestep",
            EngineGenerationInput::Sfx(_) => "stable_audio_3",
        };
        Ok(GenerationEngineResult {
            wav_path: request.output_path,
            sample_rate_hz: 48_000,
            channels: 2,
            sample_width_bits: 24,
            frames: 480,
            bytes: 2_924,
            sha256: "a".repeat(64),
            engine: engine.to_owned(),
            elapsed_seconds: 0.01,
            generation_seconds: 0.01,
            gpu_peak_allocated_bytes: 0,
            gpu_peak_reserved_bytes: 0,
            gpu_name: "mock GPU".to_owned(),
            runtime_revision: "mock-runtime".to_owned(),
            model_revision: "mock-model".to_owned(),
            mastering: None,
        })
    }
}

#[test]
fn completed_job_and_asset_survive_a_disk_backed_service_restart() {
    let directory = test_directory();
    let output_directory = directory.join("generated");
    let document_path = directory.join("project").join("project-document.json");
    let first = GenerationService::new_for_tests_without_model_runtime_admission(
        Arc::new(ImmediateEngine),
        &output_directory,
        Arc::new(ProjectDocumentStore::new(&document_path)),
    )
    .expect("first service");
    let job_id = first
        .generate_sfx(SfxGenerationParams {
            prompt: "short clean chime".to_owned(),
            ..SfxGenerationParams::default()
        })
        .expect("queue job");
    let deadline = Instant::now() + Duration::from_secs(2);
    let completed = loop {
        let state = first.get_job(&job_id).expect("job state");
        if state.status == JobStatus::Succeeded {
            break state;
        }
        assert!(Instant::now() < deadline, "mock job did not complete");
        thread::sleep(Duration::from_millis(5));
    };
    drop(first);

    assert!(document_path.is_file());
    let persisted: serde_json::Value =
        serde_json::from_slice(&fs::read(&document_path).expect("project document bytes"))
            .expect("project document JSON");
    assert_eq!(
        persisted["assets"].as_object().map(serde_json::Map::len),
        Some(1)
    );
    assert!(
        persisted["extensions"]["timbre.generation"]["jobs"]
            .get(job_id.as_str())
            .is_some()
    );

    let restarted = GenerationService::new_for_tests_without_model_runtime_admission(
        Arc::new(ImmediateEngine),
        output_directory,
        Arc::new(ProjectDocumentStore::new(document_path)),
    )
    .expect("restarted service");
    assert_eq!(restarted.get_job(&job_id).expect("restored job"), completed);
    assert_eq!(restarted.list_jobs(), vec![completed.clone()]);
    let overview = restarted.get_project_overview();
    assert_eq!(overview.display_name, "Untitled Project");
    assert_eq!(overview.generated_assets.len(), 1);
    assert_eq!(overview.recent_job, Some(completed));
    drop(restarted);
    fs::remove_dir_all(directory).expect("remove test directory");
}

#[test]
fn project_document_arrangement_plan_round_trips_through_a_disk_backed_restart() {
    let directory = test_directory();
    let document_path = directory.join("project").join("project-document.json");
    let store = Arc::new(ProjectDocumentStore::new(&document_path));
    let project_id = store
        .load()
        .expect("initial document")
        .project_id()
        .to_string();
    let dispatcher = Arc::new(ArrangementDispatcher::default());
    let use_case = PrepareAndSubmitMusicGeneration::new(
        store.clone(),
        ArrangementCompiler::default(),
        Arc::new(ArrangementIdentity),
        Arc::new(ArrangementClock),
        test_execution_admission(),
        dispatcher.clone(),
    );
    let request = arrangement_request(project_id);
    let prepared = use_case
        .prepare_and_submit(&request)
        .expect("persist arrangement");
    assert_eq!(dispatcher.calls.load(Ordering::SeqCst), 1);
    drop(use_case);
    drop(store);

    let restarted_store = Arc::new(ProjectDocumentStore::new(&document_path));
    let restarted_document = restarted_store.load().expect("restart document");
    let envelope = serde_json::to_value(
        restarted_document
            .extensions()
            .get(MUSIC_ARRANGEMENT_EXTENSION_KEY)
            .expect("arrangement extension"),
    )
    .expect("extension JSON");
    let restored = &envelope["records"][&request.request_id];
    assert_eq!(
        restored,
        &serde_json::to_value(prepared.record()).expect("prepared record JSON")
    );
    assert_eq!(
        restored["music_design_plan"]["generation_request"]["vocal_performance"],
        serde_json::to_value(&request.vocal_performance).expect("vocal JSON")
    );
    assert_eq!(
        restored["music_design_plan"]["musical_form"]["target_duration_frames"],
        serde_json::json!(request.duration_frames)
    );
    let restarted_dispatcher = Arc::new(ArrangementDispatcher::default());
    let restarted_use_case = PrepareAndSubmitMusicGeneration::new(
        restarted_store,
        ArrangementCompiler::default(),
        Arc::new(ArrangementIdentity),
        Arc::new(ArrangementClock),
        test_execution_admission(),
        restarted_dispatcher.clone(),
    );
    let replay = restarted_use_case
        .prepare_and_submit(&request)
        .expect("restart must validate and rehydrate the persisted arrangement record");
    assert!(replay.is_idempotent_replay());
    assert_eq!(replay.record(), prepared.record());
    assert_eq!(restarted_dispatcher.calls.load(Ordering::SeqCst), 0);
    fs::remove_dir_all(directory).expect("remove test directory");
}

#[test]
fn disk_backed_pending_arrangement_recovers_after_restart_without_a_new_attempt() {
    let directory = test_directory();
    let document_path = directory.join("project").join("project-document.json");
    let store = Arc::new(ProjectDocumentStore::new(&document_path));
    let request = arrangement_request(
        store
            .load()
            .expect("initial document")
            .project_id()
            .to_string(),
    );
    let dispatcher = Arc::new(ArrangementDispatcher::default());
    dispatcher.fail_next.store(true, Ordering::SeqCst);
    let first = PrepareAndSubmitMusicGeneration::new(
        store.clone(),
        ArrangementCompiler::default(),
        Arc::new(ArrangementIdentity),
        Arc::new(ArrangementClock),
        test_execution_admission(),
        dispatcher.clone(),
    );
    let error = first
        .prepare_and_submit(&request)
        .expect_err("outage leaves disk pending outbox");
    assert_eq!(error.stable_code(), "ARRANGEMENT_DISPATCH_PENDING");
    drop(first);
    drop(store);

    let restarted_store = Arc::new(ProjectDocumentStore::new(&document_path));
    let restarted = PrepareAndSubmitMusicGeneration::new(
        restarted_store,
        ArrangementCompiler::default(),
        Arc::new(ArrangementIdentity),
        Arc::new(ArrangementClock),
        test_execution_admission(),
        dispatcher.clone(),
    );
    let recovered = restarted
        .prepare_and_submit(&request)
        .expect("pending disk record recovers");
    assert!(recovered.is_idempotent_replay());
    assert_eq!(
        recovered.record().dispatch_status(),
        MusicArrangementDispatchStatusV1::Accepted
    );
    assert_eq!(dispatcher.calls.load(Ordering::SeqCst), 1);
    drop(restarted);
    fs::remove_dir_all(directory).expect("remove test directory");
}

#[test]
fn project_document_independent_stores_preserve_generation_and_arrangement_extensions() {
    let directory = test_directory();
    let document_path = directory.join("project").join("project-document.json");
    let arrangement_store = Arc::new(ProjectDocumentStore::new(&document_path));
    let generation_store = Arc::new(ProjectDocumentStore::new(&document_path));
    let project_id = arrangement_store
        .load()
        .expect("load shared project")
        .project_id()
        .to_string();
    let dispatcher = Arc::new(ArrangementDispatcher::default());
    let arrangement_use_case = PrepareAndSubmitMusicGeneration::new(
        arrangement_store.clone(),
        ArrangementCompiler::default(),
        Arc::new(ArrangementIdentity),
        Arc::new(ArrangementClock),
        test_execution_admission(),
        dispatcher,
    );
    let mut previous_revision = arrangement_store
        .load()
        .expect("initial shared revision")
        .revision()
        .get();

    for round in 0..5_u64 {
        let mut request = arrangement_request(project_id.clone());
        request.request_id = format!("music-request-v2-{round:016x}");
        let base = generation_store.load().expect("generation checkpoint base");
        let mut generation_proposal = base.document().clone();
        generation_proposal
            .set_extension(
                "timbre.generation",
                generation_checkpoint_extension(round),
                "2026-08-10T00:00:00Z",
            )
            .expect("generation checkpoint proposal");
        let generation_proposal =
            ValidatedProjectDocument::new(generation_proposal).expect("validated checkpoint");
        let barrier = Arc::new(Barrier::new(2));
        let (prepared, generation_outcome) = thread::scope(|scope| {
            let arrangement_barrier = barrier.clone();
            let request_for_thread = &request;
            let arrangement_use_case_for_thread = &arrangement_use_case;
            let arrangement = scope.spawn(move || {
                arrangement_barrier.wait();
                arrangement_use_case_for_thread.prepare_and_submit(request_for_thread)
            });
            let generation_barrier = barrier.clone();
            let generation_store_for_thread = generation_store.clone();
            let generation_proposal_for_thread = &generation_proposal;
            let generation = scope.spawn(move || {
                generation_barrier.wait();
                generation_store_for_thread
                    .compare_and_swap(base.revision(), generation_proposal_for_thread)
            });
            (
                arrangement
                    .join()
                    .expect("arrangement thread")
                    .expect("arrangement result"),
                generation
                    .join()
                    .expect("generation thread")
                    .expect("generation checkpoint result"),
            )
        });
        assert_eq!(prepared.record().request_id(), request.request_id);

        if let ProjectDocumentStoreCasOutcome::Conflict { current } = generation_outcome {
            let mut merged = current.document().clone();
            merged
                .set_extension(
                    "timbre.generation",
                    generation_checkpoint_extension(round),
                    "2026-08-10T00:00:01Z",
                )
                .expect("merge generation checkpoint");
            let merged = ValidatedProjectDocument::new(merged).expect("validated checkpoint merge");
            assert!(matches!(
                generation_store
                    .compare_and_swap(current.revision(), &merged)
                    .expect("retry generation checkpoint merge"),
                ProjectDocumentStoreCasOutcome::Applied { .. }
            ));
        }
        let current = arrangement_store.load().expect("load concurrent result");
        assert!(current.revision().get() > previous_revision);
        previous_revision = current.revision().get();
        assert!(current.extensions().contains_key("timbre.generation"));
        assert!(
            current
                .extensions()
                .contains_key(MUSIC_ARRANGEMENT_EXTENSION_KEY)
        );
    }

    drop(arrangement_use_case);
    drop(arrangement_store);
    drop(generation_store);
    let restarted = ProjectDocumentStore::new(&document_path)
        .load()
        .expect("restart after cross-instance updates");
    assert!(restarted.extensions().contains_key("timbre.generation"));
    assert!(
        restarted
            .extensions()
            .contains_key(MUSIC_ARRANGEMENT_EXTENSION_KEY)
    );
    fs::remove_dir_all(directory).expect("remove concurrent store directory");
}

fn generation_checkpoint_extension(round: u64) -> ExtensionValue {
    let job_id = format!("checkpoint-{round:016x}");
    serde_json::from_value::<ExtensionValue>(serde_json::json!({
        "jobs": {
            job_id.clone(): {
                "state": {
                    "jobId": job_id,
                    "kind": "sfx",
                    "status": "queued",
                    "progress": 0.0,
                    "stage": "queued",
                    "result": null,
                    "error": null
                },
                "input": {
                    "kind": "sfx",
                    "params": {
                        "prompt": "CAS checkpoint fixture"
                    }
                }
            }
        }
    }))
    .expect("strict generation checkpoint extension")
}

fn arrangement_request(project_id: String) -> MusicGenerationRequestV2 {
    MusicGenerationRequestV2 {
        schema_version: "2.0.0".to_owned(),
        request_id: "music-request-v2-0123456789abcdef".to_owned(),
        project_id,
        product_mode: ProductMode::Expert,
        style_profile_id: StyleProfileId::MainstreamPopBalancedV1,
        quality_policy: QualityPolicy::CandidateOnly,
        render_scope: RenderScope::FullSong,
        render_target: None,
        density_profile_id: DensityProfileId::BalancedV1,
        intentional_minimal_reason: None,
        vocal_performance: VocalPerformance {
            presence: VocalPresence::LeadVocal,
            delivery: Some(VocalDelivery::Restrained),
            foreground_priority: VocalForegroundPriority::High,
        },
        advanced_controls: None,
        arrangement_contract_version: "1.0.0".to_owned(),
        duration_frames: 480_000,
        description: "restrained vocal with a full local arrangement".to_owned(),
        lyrics: Some("A restart-safe local lyric".to_owned()),
        reference_use: ReferenceUse {
            asset_id: None,
            scope: ReferenceScope::None,
        },
        parent_candidate_sha256: None,
    }
}

fn test_directory() -> PathBuf {
    std::env::temp_dir().join(format!(
        "timbre-project-restart-{}-{}",
        std::process::id(),
        TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ))
}
