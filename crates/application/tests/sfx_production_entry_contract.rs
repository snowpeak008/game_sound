use std::{
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use timbre_application::{
    EngineGenerationInput, GenerationCancelToken, GenerationEngineError, GenerationEnginePort,
    GenerationEngineRequest, GenerationEngineResult, GenerationService,
    ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError, ProjectDocumentStorePort,
    SfxCandidateReviewService, SfxCapabilityTranslationKind, SfxCapabilityTranslationStatus,
    SfxCapabilityTranslationV1, SfxManagedArtifactRefV1, SfxProductionEntryErrorCode,
    SfxProductionEntryService, SfxProductionRequestV1, SfxProductionValidationCode,
    SfxPromptNegativePlanV1, SfxPromptNegativeStatus, SfxPromptPlanV1, SfxPromptRuntimeBindingV1,
    SfxPromptSegmentsV1, SfxPromptStrategy, SfxProviderArtifactIdentityV1, SfxProviderBatchDraftV1,
    SfxProviderCandidateDraftV1, SfxProviderCapabilityV1, SfxProviderCategoryRouteStatus,
    SfxProviderCategoryRouteV1, SfxProviderDeterministicSeedCapability, SfxProviderDurationControl,
    SfxProviderLocality, SfxProviderNegativePromptCapability, SfxProviderPlanningFailure,
    SfxProviderPlanningPort, SfxProviderPromptCapabilitiesV1, SfxProviderRuntimeIdentityV1,
    SfxProviderRuntimeSettingsV1, SfxReviewArtifactReadFailure, SfxReviewArtifactReaderPort,
    SfxReviewClock, SfxTechnicalCheckStatus, SfxTechnicalCheckV1, SfxTechnicalFailureCode,
    SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure, SfxTechnicalQaInputV1,
    SfxTechnicalQaPolicyV1, SfxTechnicalQaPort, ValidatedProjectDocument, canonical_sha256,
    finalize_sfx_technical_assessment,
};
use timbre_domain::{ExtensionValue, ProjectDocument, ProjectId, ProjectRevision};

const VALID_REQUEST: &str =
    include_str!("../../../tests/fixtures/sfx/sfx-production-request.valid.v1.json");

#[test]
fn public_request_is_strict_and_has_a_bounded_candidate_budget() {
    let request: SfxProductionRequestV1 =
        serde_json::from_str(VALID_REQUEST).expect("strict production request");
    request.validate().expect("valid request");

    let mut missing_nullable: serde_json::Value =
        serde_json::from_str(VALID_REQUEST).expect("request value");
    missing_nullable
        .as_object_mut()
        .expect("request object")
        .remove("workflow_id");
    assert!(serde_json::from_value::<SfxProductionRequestV1>(missing_nullable).is_err());

    for forbidden in [
        "prompt",
        "negative_prompt",
        "seed",
        "steps",
        "cfg",
        "model_path",
    ] {
        let mut value: serde_json::Value =
            serde_json::from_str(VALID_REQUEST).expect("request value");
        value[forbidden] = serde_json::json!(if forbidden == "seed" { 7 } else { 1 });
        assert!(
            serde_json::from_value::<SfxProductionRequestV1>(value).is_err(),
            "public request accepted provider-native field {forbidden}"
        );
    }

    for invalid_count in [1, 9] {
        let mut invalid = request.clone();
        invalid.candidate_count = invalid_count;
        let error = invalid.validate().expect_err("candidate budget must fail");
        assert_eq!(error.code, SfxProductionValidationCode::CandidateBudget);
        assert_eq!(error.field, "candidate_count");
    }
}

#[test]
fn provider_wire_requires_explicit_nullable_contract_fields() {
    let capability = capability(SfxProviderCategoryRouteStatus::SourceDevelopmentQualified);
    let mut capability_value = serde_json::to_value(&capability).expect("capability JSON");
    capability_value["category_routes"][1]
        .as_object_mut()
        .expect("category route")
        .remove("qualification_report_id");
    assert!(serde_json::from_value::<SfxProviderCapabilityV1>(capability_value).is_err());

    let request = request();
    let intent_sha256 = canonical_sha256(&request.intent).expect("intent hash");
    let capability_sha256 = canonical_sha256(&capability).expect("capability hash");
    let plan = prompt_plan(
        &request.intent,
        &capability,
        &intent_sha256,
        &capability_sha256,
        9_101,
    );
    let mut plan_value = serde_json::to_value(plan).expect("PromptPlan JSON");
    plan_value["negative_prompt"]
        .as_object_mut()
        .expect("negative prompt")
        .remove("text");
    assert!(serde_json::from_value::<SfxPromptPlanV1>(plan_value).is_err());
}

struct MemoryStore {
    document: Mutex<ProjectDocument>,
    fail_next_cas: AtomicBool,
    cas_calls: AtomicUsize,
}

impl MemoryStore {
    fn new() -> Self {
        Self {
            document: Mutex::new(
                ProjectDocument::empty(
                    ProjectId::parse("550e8400-e29b-41d4-a716-446655440000").expect("project id"),
                    "SFX Production Entry Tests",
                    "2026-08-15T00:00:00Z",
                )
                .expect("project document"),
            ),
            fail_next_cas: AtomicBool::new(false),
            cas_calls: AtomicUsize::new(0),
        }
    }

    fn fail_next_cas(&self) {
        self.fail_next_cas.store(true, Ordering::SeqCst);
    }

    fn durable_job_count(&self) -> usize {
        let document = self.document.lock().expect("document lock");
        document
            .extensions()
            .get("timbre.generation")
            .and_then(|value| serde_json::to_value(value).ok())
            .and_then(|value| {
                value
                    .get("jobs")
                    .and_then(serde_json::Value::as_object)
                    .cloned()
            })
            .map_or(0, |jobs| jobs.len())
    }

    fn durable_review_event_count(&self) -> usize {
        let document = self.document.lock().expect("document lock");
        document
            .extensions()
            .get("timbre.sfx-review")
            .and_then(|value| serde_json::to_value(value).ok())
            .and_then(|value| {
                value
                    .get("events")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
            })
            .map_or(0, |events| events.len())
    }

    fn tamper_first_candidate_steps(&self) {
        let mut document = self.document.lock().expect("document lock");
        let mut value = serde_json::to_value(
            document
                .extensions()
                .get("timbre.generation")
                .expect("generation extension"),
        )
        .expect("generation value");
        let first = value["jobs"]
            .as_object_mut()
            .and_then(|jobs| jobs.values_mut().next())
            .expect("first durable candidate");
        first["sfxProduction"]["runtimeSettings"]["steps"] = serde_json::json!(9);
        let extension = serde_json::from_value::<ExtensionValue>(value).expect("extension value");
        document
            .set_extension("timbre.generation", extension, "2026-08-15T00:00:01Z")
            .expect("tamper durable extension");
    }

    fn tamper_first_candidate_parent_fingerprint(&self) {
        let mut document = self.document.lock().expect("document lock");
        let mut value = serde_json::to_value(
            document
                .extensions()
                .get("timbre.generation")
                .expect("generation extension"),
        )
        .expect("generation value");
        let first = value["jobs"]
            .as_object_mut()
            .and_then(|jobs| jobs.values_mut().next())
            .expect("first durable candidate");
        first["sfxProduction"]["parentRequestFingerprintSha256"] =
            serde_json::json!("f".repeat(64));
        let extension = serde_json::from_value::<ExtensionValue>(value).expect("extension value");
        document
            .set_extension("timbre.generation", extension, "2026-08-15T00:00:01Z")
            .expect("tamper durable extension");
    }
}

impl ProjectDocumentStorePort for MemoryStore {
    fn load(&self) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
        ValidatedProjectDocument::new(self.document.lock().expect("document lock").clone())
    }

    fn compare_and_swap(
        &self,
        expected_revision: ProjectRevision,
        document: &ValidatedProjectDocument,
    ) -> Result<ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError> {
        self.cas_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_next_cas.swap(false, Ordering::SeqCst) {
            return Err(ProjectDocumentStoreError::new(
                "injected durable checkpoint failure",
            ));
        }
        let mut current = self.document.lock().expect("document lock");
        if current.revision() != expected_revision {
            return Ok(ProjectDocumentStoreCasOutcome::Conflict {
                current: ValidatedProjectDocument::new(current.clone())?,
            });
        }
        *current = document.document().clone();
        Ok(ProjectDocumentStoreCasOutcome::Applied {
            document: ValidatedProjectDocument::new(current.clone())?,
        })
    }
}

struct LedgerCheckingEngine {
    calls: AtomicUsize,
    durable_counts_seen: Mutex<Vec<usize>>,
    negatives_seen: Mutex<Vec<String>>,
    store: Arc<MemoryStore>,
}

impl LedgerCheckingEngine {
    fn new(store: Arc<MemoryStore>) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            durable_counts_seen: Mutex::new(Vec::new()),
            negatives_seen: Mutex::new(Vec::new()),
            store,
        }
    }
}

impl GenerationEnginePort for LedgerCheckingEngine {
    fn run(
        &self,
        request: GenerationEngineRequest,
        _progress: &mut dyn FnMut(timbre_application::EngineProgress),
        _cancel_token: &GenerationCancelToken,
    ) -> Result<GenerationEngineResult, GenerationEngineError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.durable_counts_seen
            .lock()
            .expect("observations lock")
            .push(self.store.durable_job_count());
        let EngineGenerationInput::Sfx(params) = &request.input else {
            panic!("SFX production entry dispatched a non-SFX engine input");
        };
        self.negatives_seen
            .lock()
            .expect("negative observations lock")
            .push(params.negative.clone());
        Ok(GenerationEngineResult {
            wav_path: request.output_path,
            sample_rate_hz: 48_000,
            channels: 2,
            sample_width_bits: 24,
            frames: 48_000,
            bytes: 288_044,
            sha256: "d".repeat(64),
            engine: "fake-sfx-engine".to_owned(),
            elapsed_seconds: 0.01,
            generation_seconds: 0.01,
            gpu_peak_allocated_bytes: 0,
            gpu_peak_reserved_bytes: 0,
            gpu_name: "none".to_owned(),
            runtime_revision: "fake-runtime".to_owned(),
            model_revision: "fake-model".to_owned(),
            mastering: None,
        })
    }
}

#[derive(Debug)]
struct MissingArtifactQa {
    policy: SfxTechnicalQaPolicyV1,
    policy_sha256: String,
}

impl SfxTechnicalQaPort for MissingArtifactQa {
    fn assess(
        &self,
        input: &SfxTechnicalQaInputV1,
    ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure> {
        const CHECK_IDS: [&str; 15] = [
            "artifact_closure",
            "format",
            "sample_rate",
            "sample_width",
            "channels",
            "duration",
            "silence",
            "clipping",
            "peak",
            "loudness",
            "finite_metrics",
            "duplicate",
            "tail",
            "loop_boundary",
            "loop_energy",
        ];
        finalize_sfx_technical_assessment(SfxTechnicalQaAssessmentV1 {
            schema_version: "1.0.0".to_owned(),
            policy_id: self.policy.policy_id.clone(),
            policy_sha256: self.policy_sha256.clone(),
            candidate_fingerprint_sha256: input.candidate_fingerprint_sha256.clone(),
            checks: CHECK_IDS
                .into_iter()
                .map(|check_id| SfxTechnicalCheckV1 {
                    check_id: check_id.to_owned(),
                    status: if check_id == "artifact_closure" {
                        SfxTechnicalCheckStatus::Failed
                    } else {
                        SfxTechnicalCheckStatus::NotApplicable
                    },
                    failure_code: (check_id == "artifact_closure")
                        .then_some(SfxTechnicalFailureCode::ArtifactMissing),
                    detail: "fixture result has no mastering closure".to_owned(),
                })
                .collect(),
            failure_codes: vec![SfxTechnicalFailureCode::ArtifactMissing],
            passed: false,
            metrics: None,
            artifact_closure: None,
            assessment_sha256: String::new(),
        })
        .map_err(|error| SfxTechnicalQaFailure::new(error.stable_code(), error.to_string()))
    }
}

#[derive(Debug)]
struct UnusedReviewReader;

impl SfxReviewArtifactReaderPort for UnusedReviewReader {
    fn read_verified(
        &self,
        _artifact: &SfxManagedArtifactRefV1,
        _maximum_bytes: u64,
    ) -> Result<Vec<u8>, SfxReviewArtifactReadFailure> {
        Err(SfxReviewArtifactReadFailure {
            code: "UNUSED_REVIEW_READER".to_owned(),
            message: "fixture has no reviewable artifacts".to_owned(),
        })
    }
}

#[derive(Debug)]
struct FixedReviewClock;

impl SfxReviewClock for FixedReviewClock {
    fn now_rfc3339(&self) -> String {
        "2026-08-15T00:00:02Z".to_owned()
    }
}

fn review_policy() -> SfxTechnicalQaPolicyV1 {
    serde_json::from_str(include_str!(
        "../../../schemas/sfx/profiles/sfx-technical-qa-policy.v1.json"
    ))
    .expect("technical QA policy")
}

fn review_service(
    generation: GenerationService,
    store: Arc<MemoryStore>,
) -> SfxCandidateReviewService {
    let policy = review_policy();
    let qa = Arc::new(MissingArtifactQa {
        policy: policy.clone(),
        policy_sha256: policy.sha256().expect("policy hash"),
    });
    SfxCandidateReviewService::new(
        generation,
        store,
        qa,
        Arc::new(UnusedReviewReader),
        policy,
        Arc::new(FixedReviewClock),
    )
    .expect("review service")
}

struct StaticPlanner {
    calls: AtomicUsize,
    route_status: SfxProviderCategoryRouteStatus,
    mutation: PlannerMutation,
}

#[derive(Clone, Copy)]
enum PlannerMutation {
    None,
    DuplicateSeed,
    WrongCount,
    Cloud,
    FallbackEnabled,
    SeedUnsupported,
    CategoryMismatch,
    BadIntentHash,
    RuntimeProfileMismatch,
}

impl StaticPlanner {
    fn qualified() -> Self {
        Self {
            calls: AtomicUsize::new(0),
            route_status: SfxProviderCategoryRouteStatus::SourceDevelopmentQualified,
            mutation: PlannerMutation::None,
        }
    }
}

impl SfxProviderPlanningPort for StaticPlanner {
    fn plan_candidates(
        &self,
        intent: &timbre_application::SfxProductionIntentV1,
        candidate_count: u8,
    ) -> Result<SfxProviderBatchDraftV1, SfxProviderPlanningFailure> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut capability = capability(self.route_status);
        if matches!(self.mutation, PlannerMutation::Cloud) {
            capability.locality = SfxProviderLocality::CloudRemote;
            capability.network_audio_allowed = true;
        }
        if matches!(self.mutation, PlannerMutation::FallbackEnabled) {
            capability.no_implicit_provider_fallback = false;
        }
        if matches!(self.mutation, PlannerMutation::SeedUnsupported) {
            capability.prompt.deterministic_seed =
                SfxProviderDeterministicSeedCapability::Unsupported;
        }
        let intent_sha256 = canonical_sha256(intent).expect("intent hash");
        let capability_sha256 = canonical_sha256(&capability).expect("capability hash");
        let planned_count = if matches!(self.mutation, PlannerMutation::WrongCount) {
            candidate_count - 1
        } else {
            candidate_count
        };
        let candidates = (0..planned_count)
            .map(|index| {
                let seed = if matches!(self.mutation, PlannerMutation::DuplicateSeed) {
                    9_101
                } else {
                    9_101 + u32::from(index)
                };
                let mut plan = prompt_plan(
                    intent,
                    &capability,
                    &intent_sha256,
                    &capability_sha256,
                    seed,
                );
                match self.mutation {
                    PlannerMutation::CategoryMismatch => {
                        plan.category = timbre_application::SfxCategory::Impact;
                    }
                    PlannerMutation::BadIntentHash => plan.intent_sha256 = "f".repeat(64),
                    PlannerMutation::RuntimeProfileMismatch => {
                        plan.runtime_binding.runtime_profile_id = "different-runtime".to_owned();
                    }
                    PlannerMutation::None
                    | PlannerMutation::DuplicateSeed
                    | PlannerMutation::WrongCount
                    | PlannerMutation::Cloud
                    | PlannerMutation::FallbackEnabled
                    | PlannerMutation::SeedUnsupported => {}
                }
                SfxProviderCandidateDraftV1 {
                    prompt_plan: plan,
                    runtime_settings: SfxProviderRuntimeSettingsV1 {
                        steps: 8,
                        cfg_milli: 6_000,
                    },
                }
            })
            .collect();
        Ok(SfxProviderBatchDraftV1 {
            capability,
            candidates,
        })
    }
}

fn capability(route_status: SfxProviderCategoryRouteStatus) -> SfxProviderCapabilityV1 {
    let categories = [
        timbre_application::SfxCategory::Ui,
        timbre_application::SfxCategory::Action,
        timbre_application::SfxCategory::Skill,
        timbre_application::SfxCategory::Weapon,
        timbre_application::SfxCategory::Impact,
        timbre_application::SfxCategory::Foley,
        timbre_application::SfxCategory::Ambience,
    ];
    SfxProviderCapabilityV1 {
        schema_version: "1.0.0".to_owned(),
        capability_id: "fake-local-sfx-standard-v1".to_owned(),
        provider_id: "sfx.local.fake".to_owned(),
        display_name: "Fake local SFX provider".to_owned(),
        adapter_id: "fake-sfx-adapter-v1".to_owned(),
        locality: SfxProviderLocality::LocalOffline,
        model: SfxProviderArtifactIdentityV1 {
            pack_id: "fake-sfx-model".to_owned(),
            revision: "model-revision-1".to_owned(),
            sha256: "a".repeat(64),
        },
        runtime: SfxProviderRuntimeIdentityV1 {
            profile_id: "fake-sfx-standard-8step".to_owned(),
            revision: "runtime-revision-1".to_owned(),
            sha256: "b".repeat(64),
        },
        prompt: SfxProviderPromptCapabilitiesV1 {
            positive_prompt: "supported".to_owned(),
            negative_prompt: SfxProviderNegativePromptCapability::UnsupportedNoEffect,
            strategies: vec![SfxPromptStrategy::OfficialCaptionShort],
            duration_control: SfxProviderDurationControl::Approximate,
            deterministic_seed: SfxProviderDeterministicSeedCapability::SupportedInternalOnly,
        },
        runtime_control_owner: "verified_provider_profile".to_owned(),
        category_routes: categories
            .into_iter()
            .map(|category| {
                let status = if category == timbre_application::SfxCategory::Ui {
                    route_status
                } else {
                    SfxProviderCategoryRouteStatus::DiagnosticOnly
                };
                let qualified =
                    status == SfxProviderCategoryRouteStatus::SourceDevelopmentQualified;
                SfxProviderCategoryRouteV1 {
                    category,
                    status,
                    qualification_report_id: qualified.then(|| "qualification-ui-01".to_owned()),
                    qualification_report_sha256: qualified.then(|| "c".repeat(64)),
                }
            })
            .collect(),
        network_audio_allowed: false,
        no_implicit_provider_fallback: true,
    }
}

fn prompt_plan(
    intent: &timbre_application::SfxProductionIntentV1,
    capability: &SfxProviderCapabilityV1,
    intent_sha256: &str,
    capability_sha256: &str,
    seed: u32,
) -> SfxPromptPlanV1 {
    SfxPromptPlanV1 {
        schema_version: "1.0.0".to_owned(),
        prompt_plan_id: format!("fake-ui-plan-{seed}"),
        intent_id: intent.intent_id.clone(),
        intent_sha256: intent_sha256.to_owned(),
        capability_id: capability.capability_id.clone(),
        capability_sha256: capability_sha256.to_owned(),
        provider_id: capability.provider_id.clone(),
        category: intent.category,
        strategy: SfxPromptStrategy::OfficialCaptionShort,
        segments: SfxPromptSegmentsV1 {
            core_source: intent.design.source.clone(),
            action: intent.design.action.clone(),
            material_or_energy: intent.design.materials.join(", "),
            temporal_shape: "rounded onset, two rising notes, short decay".to_owned(),
            perspective: intent.design.perspective.clone(),
            space: intent.design.space.clone(),
            recording_character: "clean close dry game interface recording".to_owned(),
        },
        compiled_positive_text:
            "Compact two-note game interface confirmation, gentle upward motion, warm and dry."
                .to_owned(),
        negative_prompt: SfxPromptNegativePlanV1 {
            status: SfxPromptNegativeStatus::OmittedUnsupportedNoEffect,
            text: None,
            source_constraints_preserved_in_review: true,
        },
        runtime_binding: SfxPromptRuntimeBindingV1 {
            seed,
            duration_ms: intent.design.temporal.target_ms,
            runtime_profile_id: capability.runtime.profile_id.clone(),
            runtime_profile_sha256: capability.runtime.sha256.clone(),
            controls_owned_by: "verified_provider_profile".to_owned(),
        },
        capability_translations: vec![SfxCapabilityTranslationV1 {
            capability: SfxCapabilityTranslationKind::NegativePrompt,
            source_value: "speech, music bed, harsh whistle, repeated loop".to_owned(),
            provider_value: "not sent because provider declares no effect".to_owned(),
            status: SfxCapabilityTranslationStatus::OmittedUnsupported,
        }],
        no_implicit_provider_fallback: true,
        human_review_required: true,
    }
}

fn service(store: Arc<MemoryStore>, engine: Arc<LedgerCheckingEngine>) -> GenerationService {
    GenerationService::new_for_tests_without_model_runtime_admission(
        engine,
        std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("sfx-production-entry-tests"),
        store,
    )
    .expect("generation service")
}

fn request() -> SfxProductionRequestV1 {
    serde_json::from_str(VALID_REQUEST).expect("strict request")
}

#[test]
fn valid_batch_is_checkpointed_atomically_and_replays_without_replanning() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let planner = Arc::new(StaticPlanner::qualified());
    let entry = SfxProductionEntryService::new(generation.clone(), planner.clone());

    let first = entry.submit(request()).expect("first submit");
    assert_eq!(first.candidates.len(), 3);
    assert!(!first.idempotent_replay);
    assert_eq!(store.durable_job_count(), 3);

    let replay = entry.submit(request()).expect("idempotent replay");
    assert!(replay.idempotent_replay);
    assert_eq!(replay.candidates, first.candidates);
    assert_eq!(planner.calls.load(Ordering::SeqCst), 1);

    let deadline = Instant::now() + Duration::from_secs(2);
    while engine.calls.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(engine.calls.load(Ordering::SeqCst), 3);
    assert!(
        engine
            .negatives_seen
            .lock()
            .expect("negative observations")
            .iter()
            .all(String::is_empty),
        "unsupported negative prompt must project to the worker's explicit omitted value"
    );
    assert!(
        engine
            .durable_counts_seen
            .lock()
            .expect("observations")
            .iter()
            .all(|count| *count == 3),
        "every engine call must observe the complete durable batch"
    );

    let mut changed = request();
    changed.intent.design.action = "A different downward closing gesture".to_owned();
    let conflict = entry.submit(changed).expect_err("same id changed payload");
    assert_eq!(conflict.code, SfxProductionEntryErrorCode::RequestConflict);
    assert_eq!(conflict.stable_code(), "SFX_PRODUCTION_REQUEST_CONFLICT");
    assert_eq!(planner.calls.load(Ordering::SeqCst), 1);
}

#[test]
fn route_and_candidate_failures_happen_before_persistence_or_dispatch() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let unqualified = Arc::new(StaticPlanner {
        calls: AtomicUsize::new(0),
        route_status: SfxProviderCategoryRouteStatus::DiagnosticOnly,
        mutation: PlannerMutation::None,
    });
    let entry = SfxProductionEntryService::new(generation.clone(), unqualified);
    let error = entry.submit(request()).expect_err("diagnostic route");
    assert_eq!(error.code, SfxProductionEntryErrorCode::RouteUnqualified);
    assert_eq!(store.durable_job_count(), 0);
    assert_eq!(engine.calls.load(Ordering::SeqCst), 0);

    let duplicate = Arc::new(StaticPlanner {
        calls: AtomicUsize::new(0),
        route_status: SfxProviderCategoryRouteStatus::SourceDevelopmentQualified,
        mutation: PlannerMutation::DuplicateSeed,
    });
    let entry = SfxProductionEntryService::new(generation, duplicate);
    let error = entry
        .submit(request())
        .expect_err("duplicate internal seed");
    assert_eq!(
        error.code,
        SfxProductionEntryErrorCode::CandidatePlanInvalid
    );
    assert_eq!(store.durable_job_count(), 0);
    assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn malformed_provider_plans_fail_closed_before_the_generation_ledger() {
    for (mutation, expected) in [
        (
            PlannerMutation::WrongCount,
            SfxProductionEntryErrorCode::CandidatePlanInvalid,
        ),
        (
            PlannerMutation::Cloud,
            SfxProductionEntryErrorCode::CapabilityInvalid,
        ),
        (
            PlannerMutation::FallbackEnabled,
            SfxProductionEntryErrorCode::CapabilityInvalid,
        ),
        (
            PlannerMutation::SeedUnsupported,
            SfxProductionEntryErrorCode::CapabilityInvalid,
        ),
        (
            PlannerMutation::CategoryMismatch,
            SfxProductionEntryErrorCode::PromptPlanInvalid,
        ),
        (
            PlannerMutation::BadIntentHash,
            SfxProductionEntryErrorCode::PromptPlanInvalid,
        ),
        (
            PlannerMutation::RuntimeProfileMismatch,
            SfxProductionEntryErrorCode::PromptPlanInvalid,
        ),
    ] {
        let store = Arc::new(MemoryStore::new());
        let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
        let generation = service(Arc::clone(&store), Arc::clone(&engine));
        let planner = Arc::new(StaticPlanner {
            calls: AtomicUsize::new(0),
            route_status: SfxProviderCategoryRouteStatus::SourceDevelopmentQualified,
            mutation,
        });
        let entry = SfxProductionEntryService::new(generation, planner);
        let error = entry
            .submit(request())
            .expect_err("malformed provider plan");
        assert_eq!(error.code, expected);
        assert_eq!(store.durable_job_count(), 0);
        assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn failed_durable_checkpoint_leaves_no_partial_batch_or_engine_call() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let planner = Arc::new(StaticPlanner::qualified());
    let entry = SfxProductionEntryService::new(generation.clone(), planner);
    store.fail_next_cas();

    let error = entry.submit(request()).expect_err("checkpoint failure");
    assert_eq!(error.code, SfxProductionEntryErrorCode::Generation);
    assert_eq!(store.durable_job_count(), 0);
    assert!(generation.list_jobs().is_empty());
    assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
}

#[test]
fn restart_rejects_a_tampered_candidate_projection() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let entry =
        SfxProductionEntryService::new(generation.clone(), Arc::new(StaticPlanner::qualified()));
    entry.submit(request()).expect("first submit");

    let deadline = Instant::now() + Duration::from_secs(2);
    while generation
        .list_jobs()
        .iter()
        .any(|job| !job.status.is_terminal())
        && Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        generation
            .list_jobs()
            .iter()
            .all(|job| job.status.is_terminal())
    );
    store.tamper_first_candidate_steps();

    let restarted_engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let error = GenerationService::new_for_tests_without_model_runtime_admission(
        restarted_engine,
        std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("sfx-production-entry-restart-tests"),
        store,
    )
    .expect_err("tampered durable candidate must fail startup");
    assert_eq!(error.stable_code(), "GENERATION_PERSISTENCE");
}

#[test]
fn restart_rejects_a_tampered_parent_request_fingerprint() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let entry =
        SfxProductionEntryService::new(generation.clone(), Arc::new(StaticPlanner::qualified()));
    entry.submit(request()).expect("first submit");

    let deadline = Instant::now() + Duration::from_secs(2);
    while generation
        .list_jobs()
        .iter()
        .any(|job| !job.status.is_terminal())
        && Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(5));
    }
    store.tamper_first_candidate_parent_fingerprint();

    let restarted_engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let error = GenerationService::new_for_tests_without_model_runtime_admission(
        restarted_engine,
        std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("sfx-production-parent-fingerprint-restart-tests"),
        store,
    )
    .expect_err("tampered parent request fingerprint must fail startup");
    assert_eq!(error.stable_code(), "GENERATION_PERSISTENCE");
}

#[test]
fn concurrent_first_flight_commits_one_logical_candidate_batch() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let planner = Arc::new(StaticPlanner::qualified());
    let entry = SfxProductionEntryService::new(generation, planner);
    let barrier = Arc::new(Barrier::new(50));
    let handles = (0..50)
        .map(|_| {
            let entry = entry.clone();
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                entry.submit(request()).expect("concurrent submit")
            })
        })
        .collect::<Vec<_>>();
    let receipts = handles
        .into_iter()
        .map(|handle| handle.join().expect("join submit"))
        .collect::<Vec<_>>();
    let first = &receipts[0].candidates;
    assert!(receipts.iter().all(|receipt| receipt.candidates == *first));
    assert_eq!(store.durable_job_count(), 3);

    let deadline = Instant::now() + Duration::from_secs(2);
    while engine.calls.load(Ordering::SeqCst) < 3 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(engine.calls.load(Ordering::SeqCst), 3);
}

#[test]
fn fifty_way_review_sync_is_idempotent_and_restart_preserves_the_true_denominator() {
    let store = Arc::new(MemoryStore::new());
    let engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let generation = service(Arc::clone(&store), Arc::clone(&engine));
    let entry =
        SfxProductionEntryService::new(generation.clone(), Arc::new(StaticPlanner::qualified()));
    let request = request();
    let request_id = request.request_id.clone();
    entry.submit(request).expect("production batch");
    let deadline = Instant::now() + Duration::from_secs(2);
    while generation
        .list_jobs()
        .iter()
        .any(|job| !job.status.is_terminal())
        && Instant::now() < deadline
    {
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        generation
            .list_jobs()
            .iter()
            .all(|job| job.status.is_terminal())
    );

    let review = review_service(generation.clone(), Arc::clone(&store));
    let barrier = Arc::new(Barrier::new(50));
    let handles = (0..50)
        .map(|_| {
            let review = review.clone();
            let barrier = Arc::clone(&barrier);
            let request_id = request_id.clone();
            thread::spawn(move || {
                barrier.wait();
                review
                    .sync_batch(&request_id)
                    .expect("concurrent review sync")
            })
        })
        .collect::<Vec<_>>();
    let projections = handles
        .into_iter()
        .map(|handle| handle.join().expect("join review sync"))
        .collect::<Vec<_>>();
    assert!(projections.iter().all(|batch| {
        batch.summary.expected_candidate_count == 3
            && batch.summary.observed_candidate_count == 3
            && batch.summary.technical_rejection_count == 3
            && !batch.qualification_granted
    }));
    assert_eq!(store.durable_review_event_count(), 1);

    let restarted_engine = Arc::new(LedgerCheckingEngine::new(Arc::clone(&store)));
    let restarted_generation = service(Arc::clone(&store), restarted_engine);
    let restarted_review = review_service(restarted_generation, Arc::clone(&store));
    let restored = restarted_review
        .get_batch(&request_id)
        .expect("restored batch");
    assert_eq!(restored.summary.observed_candidate_count, 3);
    assert_eq!(restored.summary.technical_rejection_count, 3);
    assert_eq!(store.durable_review_event_count(), 1);
}
