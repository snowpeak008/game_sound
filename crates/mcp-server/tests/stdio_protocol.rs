use std::{
    fs,
    io::{Cursor, ErrorKind},
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
    sync::{Arc, Barrier, Mutex, mpsc},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use timbre_application::{
    AiError, AiProvider, AiProviderError, AiProviderService, AiProviderStorePort, AiProviderType,
    AppService, ArrangementCompiler, ArrangementRouteAssessmentV1, ArrangementRouteComponentV1,
    ArrangementRouteDependencySnapshotV1, ArrangementRouteRequestV1, ArrangementRouteResolverPort,
    EngineProgress, ExpertGenerationService, GenerationCancelToken, GenerationEngineError,
    GenerationEnginePort, GenerationEngineRequest, GenerationEngineResult, GenerationService,
    LocalAttemptIdentityGenerator, ModelPackRuntimeState, ModelPackRuntimeStatus,
    ModelRuntimeCapability, ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode,
    ModelRuntimeOverview, ModelRuntimePort, MusicArrangementPreSpawnAdmissionRegistry,
    MusicExecutionAdmissionPort, MusicExecutionAdmissionService, MusicGenerationEntryService,
    NoExternalMusicArrangementDeliveryAdmission, PrepareAndSubmitMusicGeneration,
    ProjectDocumentStorePort, PromptWriterPort, SystemMusicArrangementClock,
    UnavailableReferenceUsePolicy, WaveformService,
};
use timbre_infrastructure::{
    music_arrangement_dispatcher::GenerationServiceMusicArrangementDispatcher,
    project_document_store::ProjectDocumentStore, waveform::PcmWavPeakReader,
};
use timbre_mcp_server::McpServer;

static TEST_DIRECTORY_SEQUENCE: AtomicU64 = AtomicU64::new(1);

struct RecordingEngine {
    requests: mpsc::Sender<GenerationEngineRequest>,
}

struct ReadyModelRuntime;

struct MissingMusicModelRuntime;

struct UnreadableMusicModelRuntime;

struct UnusedPromptWriter;

struct CountingPromptWriter {
    calls: AtomicUsize,
}

struct FixedPromptWriter {
    calls: AtomicUsize,
    response: String,
}

struct SingleAiProviderStore;

struct MutableAiProviderStore {
    providers: Mutex<Vec<AiProvider>>,
    loads: AtomicUsize,
}

#[derive(Default)]
struct EmptyAiProviderStore;

/// The accepted-path MCP tests use an explicit, validator-closed test authority. Production MCP
/// composition never imports this type: its route resolver remains the live ModelPack adapter.
/// The LM evidence below is declared directly for the fixture, never inferred from a path or
/// defaults.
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

impl AiProviderStorePort for EmptyAiProviderStore {
    fn load(&self) -> Result<Vec<AiProvider>, AiProviderError> {
        Ok(Vec::new())
    }

    fn save(&self, _providers: &[AiProvider]) -> Result<(), AiProviderError> {
        Ok(())
    }
}

impl AiProviderStorePort for SingleAiProviderStore {
    fn load(&self) -> Result<Vec<AiProvider>, AiProviderError> {
        Ok(vec![AiProvider {
            id: "writer-a".to_owned(),
            name: "Writer A".to_owned(),
            provider_type: AiProviderType::OpenAiCompatible,
            api_key: "test-key".to_owned(),
            base_url: "https://example.invalid/v1".to_owned(),
            model: "test-writer".to_owned(),
            is_default: true,
        }])
    }

    fn save(&self, _providers: &[AiProvider]) -> Result<(), AiProviderError> {
        Ok(())
    }
}

impl MutableAiProviderStore {
    fn new(providers: Vec<AiProvider>) -> Self {
        Self {
            providers: Mutex::new(providers),
            loads: AtomicUsize::new(0),
        }
    }

    fn set_default(&self, id: &str) {
        let mut providers = self
            .providers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for provider in &mut *providers {
            provider.is_default = provider.id == id;
        }
    }
}

impl AiProviderStorePort for MutableAiProviderStore {
    fn load(&self) -> Result<Vec<AiProvider>, AiProviderError> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(self
            .providers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone())
    }

    fn save(&self, providers: &[AiProvider]) -> Result<(), AiProviderError> {
        *self
            .providers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = providers.to_vec();
        Ok(())
    }
}

impl PromptWriterPort for UnusedPromptWriter {
    fn write_prompt(
        &self,
        _provider: &AiProvider,
        _system: &str,
        _user: &str,
    ) -> Result<String, AiError> {
        panic!("direct v2 protocol tests must not invoke Prompt Writer")
    }
}

impl PromptWriterPort for CountingPromptWriter {
    fn write_prompt(
        &self,
        _provider: &AiProvider,
        _system: &str,
        _user: &str,
    ) -> Result<String, AiError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(r#"{"prompt":"durable expert prompt","lyrics":""}"#.to_owned())
    }
}

impl PromptWriterPort for FixedPromptWriter {
    fn write_prompt(
        &self,
        _provider: &AiProvider,
        _system: &str,
        _user: &str,
    ) -> Result<String, AiError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.response.clone())
    }
}

impl ModelRuntimePort for ReadyModelRuntime {
    fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
        Ok(ModelRuntimeOverview {
            mode: ModelRuntimeMode::Portable,
            model_pack_directory: "C:/test/modelpacks".to_owned(),
            music_ready: true,
            sound_effects_ready: true,
            packs: vec![
                ModelPackRuntimeState {
                    pack_id: "acestep-1.5-music".to_owned(),
                    display_name: "ACE-Step 1.5 music".to_owned(),
                    capability: ModelRuntimeCapability::Music,
                    status: ModelPackRuntimeStatus::Installed,
                    version: Some("test".to_owned()),
                    expected_directory: "C:/test/modelpacks/acestep-1.5-music".to_owned(),
                    detail: None,
                },
                ModelPackRuntimeState {
                    pack_id: "stable-audio-3-small-sfx".to_owned(),
                    display_name: "Stable Audio 3 Small SFX".to_owned(),
                    capability: ModelRuntimeCapability::SoundEffects,
                    status: ModelPackRuntimeStatus::Installed,
                    version: Some("test".to_owned()),
                    expected_directory: "C:/test/modelpacks/stable-audio-3-small-sfx".to_owned(),
                    detail: None,
                },
            ],
        })
    }
}

impl ModelRuntimePort for MissingMusicModelRuntime {
    fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
        Ok(ModelRuntimeOverview {
            mode: ModelRuntimeMode::Portable,
            model_pack_directory: "C:/test/modelpacks".to_owned(),
            music_ready: false,
            sound_effects_ready: true,
            packs: vec![
                ModelPackRuntimeState {
                    pack_id: "acestep-1.5-music".to_owned(),
                    display_name: "ACE-Step 1.5 music".to_owned(),
                    capability: ModelRuntimeCapability::Music,
                    status: ModelPackRuntimeStatus::Missing,
                    version: None,
                    expected_directory: "C:/test/modelpacks/acestep-1.5-music".to_owned(),
                    detail: Some("install the music ModelPack".to_owned()),
                },
                ModelPackRuntimeState {
                    pack_id: "stable-audio-3-small-sfx".to_owned(),
                    display_name: "Stable Audio 3 Small SFX".to_owned(),
                    capability: ModelRuntimeCapability::SoundEffects,
                    status: ModelPackRuntimeStatus::Installed,
                    version: Some("test".to_owned()),
                    expected_directory: "C:/test/modelpacks/stable-audio-3-small-sfx".to_owned(),
                    detail: None,
                },
            ],
        })
    }
}

impl ModelRuntimePort for UnreadableMusicModelRuntime {
    fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
        Ok(ModelRuntimeOverview {
            mode: ModelRuntimeMode::Portable,
            model_pack_directory: "C:/test/modelpacks".to_owned(),
            music_ready: false,
            sound_effects_ready: true,
            packs: vec![
                ModelPackRuntimeState {
                    pack_id: "acestep-1.5-music".to_owned(),
                    display_name: "ACE-Step 1.5 music".to_owned(),
                    capability: ModelRuntimeCapability::Music,
                    status: ModelPackRuntimeStatus::Invalid,
                    version: None,
                    expected_directory: "C:/test/modelpacks/acestep-1.5-music".to_owned(),
                    detail: Some(
                        "the local ModelPack cannot be read; check access and replace the pack"
                            .to_owned(),
                    ),
                },
                ModelPackRuntimeState {
                    pack_id: "stable-audio-3-small-sfx".to_owned(),
                    display_name: "Stable Audio 3 Small SFX".to_owned(),
                    capability: ModelRuntimeCapability::SoundEffects,
                    status: ModelPackRuntimeStatus::Installed,
                    version: Some("test".to_owned()),
                    expected_directory: "C:/test/modelpacks/stable-audio-3-small-sfx".to_owned(),
                    detail: None,
                },
            ],
        })
    }

    fn admit_capability(
        &self,
        capability: ModelRuntimeCapability,
    ) -> Result<(), ModelRuntimeError> {
        match capability {
            ModelRuntimeCapability::Music => Err(ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackIoError,
                "acestep-1.5-music",
                ModelRuntimeCapability::Music,
                "check local ModelPack access and replace the pack if it remains unreadable",
            )),
            ModelRuntimeCapability::SoundEffects => Ok(()),
        }
    }
}

impl GenerationEnginePort for RecordingEngine {
    fn run(
        &self,
        request: GenerationEngineRequest,
        _progress: &mut dyn FnMut(EngineProgress),
        _cancel_token: &GenerationCancelToken,
    ) -> Result<GenerationEngineResult, GenerationEngineError> {
        self.requests
            .send(request.clone())
            .expect("record generation request");
        Ok(GenerationEngineResult {
            wav_path: request.output_path,
            sample_rate_hz: 48_000,
            channels: 2,
            sample_width_bits: 24,
            frames: 48_000,
            bytes: 288_044,
            sha256: "0".repeat(64),
            engine: "test-stub".to_owned(),
            elapsed_seconds: 0.01,
            generation_seconds: 0.01,
            gpu_peak_allocated_bytes: 0,
            gpu_peak_reserved_bytes: 0,
            gpu_name: "test".to_owned(),
            runtime_revision: "test".to_owned(),
            model_revision: "test".to_owned(),
            mastering: None,
        })
    }
}

#[test]
fn initialize_and_tools_list_expose_gui_and_orchestration_use_cases() {
    let (server, _requests, output_directory, _project_id) = test_server();
    let input = [
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2024-11-05" }
        }),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
            "params": {}
        }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": { "name": "get_sfx_stage_a_preparation", "arguments": {} }
        }),
    ]
    .into_iter()
    .map(|frame| format!("{frame}\n"))
    .collect::<String>();
    let responses = run_frames(&server, &input);

    assert_eq!(responses.len(), 3, "notification must not emit a response");
    assert_eq!(responses[0]["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(
        responses[0]["result"]["serverInfo"]["name"],
        "timbre-mcp-server"
    );
    let tools = responses[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    let names = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name"))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "preview_music_arrangement_v2",
            "submit_music_v2",
            "submit_expert_music_v2",
            "list_music_candidates_v2",
            "submit_sfx_production",
            "get_sfx_production_route_overview",
            "get_sfx_stage_a_preparation",
            "list_sfx_review_batches",
            "get_job",
            "list_jobs",
            "get_project_overview",
            "cancel_job",
            "get_app_info",
            "get_model_runtime_overview",
            "get_capabilities",
            "get_waveform_peaks",
        ]
    );
    let preparation = &responses[2]["result"]["structuredContent"];
    assert_eq!(preparation["expectedTrialCount"], 48);
    assert_eq!(preparation["realRunAuthorized"], false);
    assert_eq!(preparation["qualificationGranted"], false);
    let preparation_text = preparation.to_string().to_ascii_lowercase();
    for private in [
        "104729", "130363", "155921", "provider", "model", "runtime", "path",
    ] {
        assert!(!preparation_text.contains(private), "leaked {private}");
    }
    assert!(tools.iter().all(|tool| tool["inputSchema"].is_object()));
    let sfx = tools
        .iter()
        .find(|tool| tool["name"] == "submit_sfx_production")
        .expect("model-independent SFX tool");
    assert_eq!(sfx["inputSchema"]["additionalProperties"], false);
    assert_eq!(
        sfx["inputSchema"]["properties"]["candidateCount"]["minimum"],
        2
    );
    assert_eq!(
        sfx["inputSchema"]["properties"]["intent"]["properties"]["masteringProfile"]["enum"]
            .as_array()
            .expect("mastering profile enum")
            .len(),
        9
    );
    let waveform = tools
        .iter()
        .find(|tool| tool["name"] == "get_waveform_peaks")
        .expect("waveform tool");
    assert_eq!(
        waveform["inputSchema"]["required"],
        json!(["jobId", "buckets"])
    );
    let music = tools
        .iter()
        .find(|tool| tool["name"] == "submit_music_v2")
        .expect("music tool");
    assert_eq!(music["inputSchema"]["additionalProperties"], false);
    assert!(music["inputSchema"]["properties"]["request"].is_object());
    assert!(
        music["inputSchema"]["properties"]
            .get("instrumentLayer")
            .is_none()
    );
    assert!(tools.iter().all(|tool| tool["outputSchema"].is_object()));

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn document_projection_tools_share_the_application_use_case() {
    let (server, requests, output_directory, _project_id) = test_server();
    assert_eq!(call_empty_tool(&server, "list_jobs"), json!([]));
    let overview = call_empty_tool(&server, "get_project_overview");
    assert_eq!(overview["displayName"], "Untitled Project");
    assert_eq!(overview["recentJob"], Value::Null);
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn model_independent_sfx_tool_never_falls_back_to_the_legacy_generation_surface() {
    let (server, requests, output_directory, _project_id) = test_server();
    let responses = run_frames(
        &server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": "sfx-call",
                "method": "tools/call",
                "params": {
                    "name": "get_sfx_production_route_overview",
                    "arguments": {}
                }
            })
        ),
    );

    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["result"]["isError"], true);
    let content = response_content(&responses[0]);
    assert_eq!(content["code"], "SFX_PRODUCTION_ENTRY_UNAVAILABLE");
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn orchestration_submission_is_idempotent_and_capabilities_are_structured() {
    let (server, requests, output_directory, project_id) = test_server();
    let call = |prompt: &str| {
        run_frames(
            &server,
            &format!(
                "{}\n",
                json!({
                    "jsonrpc": "2.0",
                    "id": "orchestrated-music",
                    "method": "tools/call",
                    "params": {
                        "name": "submit_music_v2",
                        "arguments": {
                            "request": music_request(&project_id, "music-request-v2-0123456789abcdef", prompt)
                        }
                    }
                })
            ),
        )
    };

    let first = call("warm orchestral underscore");
    let repeated = call("warm orchestral underscore");
    let job_id = response_content(&first[0])["jobReference"]
        .as_str()
        .unwrap_or_else(|| panic!("orchestrated job response: {}", first[0]))
        .to_owned();
    assert_eq!(
        job_id,
        response_content(&repeated[0])["jobReference"]
            .as_str()
            .expect("repeated orchestrated job id")
    );
    requests
        .recv_timeout(Duration::from_secs(2))
        .expect("one orchestrated generation dispatch");
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());

    let conflict = call("different music payload");
    assert_eq!(conflict[0]["result"]["isError"], true);
    assert_eq!(
        response_content(&conflict[0])["code"],
        "ARRANGEMENT_DISPATCH_CONFLICT"
    );

    let capabilities = call_empty_tool(&server, "get_capabilities");
    assert_eq!(capabilities["apiVersion"], "2.0");
    assert_eq!(capabilities["transport"], "stdio");
    assert_eq!(
        capabilities["generation"]["music"]["musicContractVersion"],
        2
    );
    assert_eq!(
        capabilities["generation"]["music"]["styleProfiles"]
            .as_array()
            .expect("seven frozen profiles")
            .len(),
        7
    );
    assert_eq!(
        capabilities["generation"]["music"]["modePermissions"]["simple"]["qualityPolicies"],
        json!(["arrangement_guarded"])
    );
    let route_readiness = &capabilities["generation"]["music"]["routeReadiness"];
    assert_eq!(route_readiness["schemaVersion"], "1.0.0");
    assert_eq!(
        route_readiness["genericAceSingleMixSubstrate"]["visibility"],
        "internal_only"
    );
    assert_eq!(
        route_readiness["genericAceSingleMixSubstrate"]["status"],
        "blocked"
    );
    assert_eq!(
        route_readiness["genericAceSingleMixSubstrate"]["vocalPerformance"],
        json!({ "presence": "instrumental", "delivery": null, "foregroundPriority": "none" })
    );
    assert!(
        route_readiness["genericAceSingleMixSubstrate"]["vocalPerformance"]
            .get("foreground_priority")
            .is_none(),
        "MCP route overview must not leak private snake_case nested fields"
    );
    assert_eq!(
        route_readiness["genericAceSingleMixSubstrate"]["componentEvidence"],
        json!([]),
        "the conservative capability oracle must not expose test-only LM evidence"
    );
    assert_eq!(
        route_readiness["genericAceSingleMixSubstrate"]["dependencyFingerprintSha256"],
        Value::Null,
        "the conservative capability oracle must not expose the test execution fingerprint"
    );
    assert_eq!(
        route_readiness["publicExpertCandidateProfiles"]
            .as_array()
            .expect("seven explicit public expert profiles")
            .len(),
        7
    );
    assert!(
        route_readiness["publicExpertCandidateProfiles"]
            .as_array()
            .expect("public profile states")
            .iter()
            .all(|entry| entry["status"] == "blocked"
                && entry["lmThinking"] == true
                && entry["dependencyFingerprintSha256"].is_null()
                && entry["componentEvidence"] == json!([]))
    );
    assert_eq!(
        route_readiness["guardedFullSongRoutes"]
            .as_array()
            .expect("guarded states")
            .iter()
            .filter(|entry| entry["status"] == "blocked")
            .count(),
        3
    );
    assert_eq!(
        route_readiness["sectionCandidateRoute"]["status"],
        "blocked"
    );
    assert_eq!(route_readiness["layerCandidateRoute"]["status"], "blocked");
    assert_eq!(
        capabilities["generation"]["music"]["finalAcceptance"],
        "human-review-required"
    );
    assert_eq!(
        capabilities["generation"]["music"]["totalController"],
        "not-implemented"
    );
    assert_eq!(capabilities["orchestration"]["requestIdempotency"], true);
    assert_eq!(
        capabilities["expertMode"]["networkScope"],
        "prompt-writer-text-only"
    );
    assert_eq!(capabilities["modelRuntime"]["musicReady"], true);

    let overview = call_empty_tool(&server, "get_model_runtime_overview");
    assert_eq!(overview["mode"], "portable");
    assert_eq!(overview["musicReady"], true);
    assert_eq!(overview["packs"][0]["packId"], "acestep-1.5-music");
    wait_for_job_terminal(&server, &job_id);

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn test_only_execution_route_authority_is_absent_from_capability_and_release_composition() {
    let test_source = include_str!("stdio_protocol.rs");
    let overview_override = ["with_music_route_", "overview"].concat();
    assert!(
        !test_source.contains(&overview_override),
        "stdio accepted-path composition must leave capability overview on the conservative authority"
    );

    let production_source = include_str!("../src/lib.rs");
    let test_resolver_name = ["TestRoute", "Resolver"].concat();
    assert!(
        !production_source.contains(&test_resolver_name),
        "the test-only execution resolver must not enter the release surface"
    );
    assert!(production_source.contains("ModelPackArrangementRouteResolver"));
    let production_overview = ["MusicRouteOverview", "Service::new(route_resolver)"].concat();
    assert!(production_source.contains(&production_overview));
}

#[test]
fn application_validation_errors_are_returned_as_mcp_tool_errors() {
    let (server, _requests, output_directory, _project_id) = test_server();
    let responses = run_frames(
        &server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "submit_sfx_production",
                    "arguments": { "prompt": "", "seed": 1, "steps": 50, "cfg": 7 }
                }
            })
        ),
    );

    assert_eq!(responses[0]["result"]["isError"], true);
    let content = response_content(&responses[0]);
    assert_eq!(content["code"], "MCP_INVALID_ARGUMENTS");
    assert!(content["message"].as_str().is_some_and(
        |message| message.contains("unknown field") || message.contains("missing field")
    ));

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn model_runtime_overview_is_read_only_for_the_project_document_and_job_ledger() {
    let (server, _requests, output_directory, _project_id) = test_server();
    let project_document = output_directory
        .join("project")
        .join("project-document.json");
    let document_before = fs::read(&project_document)
        .expect("generation service initialization creates the initial ProjectDocument");

    let overview = call_empty_tool(&server, "get_model_runtime_overview");

    assert_eq!(overview["mode"], "portable");
    assert!(
        call_empty_tool(&server, "list_jobs")
            .as_array()
            .is_some_and(Vec::is_empty)
    );
    assert_eq!(
        fs::read(&project_document).expect("ProjectDocument remains readable"),
        document_before,
        "a read-only model inventory query must not mutate ProjectDocument"
    );

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn missing_modelpack_rejects_mcp_generation_before_engine_dispatch() {
    let (server, requests, output_directory, project_id) =
        test_server_with_model_runtime(Arc::new(MissingMusicModelRuntime));
    let responses = run_frames(
        &server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": "missing-music-pack",
                "method": "tools/call",
                "params": {
                    "name": "submit_music_v2",
                    "arguments": {
                        "request": music_request(&project_id, "music-request-v2-0123456789abcdea", "warm strings")
                    }
                }
            })
        ),
    );

    assert_eq!(responses[0]["result"]["isError"], true);
    let error = response_content(&responses[0]);
    assert_eq!(error["code"], "MODELPACK_NOT_INSTALLED");
    assert_eq!(error["packId"], "acestep-1.5-music");
    assert_eq!(error["capability"], "music");
    assert!(
        error["guidance"]
            .as_str()
            .is_some_and(|guidance| !guidance.is_empty())
    );
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());
    assert!(
        call_empty_tool(&server, "list_jobs")
            .as_array()
            .is_some_and(Vec::is_empty),
        "failed admission must not create a job ledger entry"
    );

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn missing_modelpack_rejects_expert_before_provider_or_prompt_writer_network() {
    let (server, requests, output_directory, project_id) =
        test_server_with_model_runtime(Arc::new(MissingMusicModelRuntime));
    let responses = run_frames(
        &server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": "missing-pack-expert",
                "method": "tools/call",
                "params": {
                    "name": "submit_expert_music_v2",
                    "arguments": {
                        "request": music_request(&project_id, "music-request-v2-0123456789abcdec", "warm expert text"),
                        "providerId": "writer-that-must-not-be-read"
                    }
                }
            })
        ),
    );

    assert_eq!(responses[0]["result"]["isError"], true);
    let error = response_content(&responses[0]);
    assert_eq!(error["code"], "MODELPACK_NOT_INSTALLED");
    assert_eq!(error["packId"], "acestep-1.5-music");
    // The harness writer panics on every invocation. Reaching this assertion proves the
    // ModelPack gate fired before provider lookup or Prompt Writer networking.
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());
    assert!(
        call_empty_tool(&server, "list_music_candidates_v2")
            .as_array()
            .is_some_and(Vec::is_empty),
        "missing ModelPack must not persist an expert candidate"
    );

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn expert_same_request_reuses_strict_persisted_text_without_a_second_writer_call() {
    let writer = Arc::new(CountingPromptWriter {
        calls: AtomicUsize::new(0),
    });
    let (server, requests, output_directory, project_id) =
        test_server_with_expert_writer(writer.clone());
    let request_id = "music-request-v2-0123456789abcdf7";
    let call = |description: &str, provider_id: &str| {
        run_frames(
            &server,
            &format!(
                "{}\n",
                json!({
                    "jsonrpc": "2.0",
                    "id": "expert-replay",
                    "method": "tools/call",
                    "params": {
                        "name": "submit_expert_music_v2",
                        "arguments": {
                            "request": music_request(&project_id, request_id, description),
                            "providerId": provider_id
                        }
                    }
                })
            ),
        )
    };

    let first = call("durable expert intent", "writer-a");
    assert_eq!(first[0]["result"]["isError"], false);
    let first_content = response_content(&first[0]);
    let job_id = first_content["jobReference"]
        .as_str()
        .expect("first expert job reference")
        .to_owned();
    assert_eq!(writer.calls.load(Ordering::SeqCst), 1);
    requests
        .recv_timeout(Duration::from_secs(2))
        .expect("first expert request dispatches one engine job");

    let replay = call("durable expert intent", "writer-a");
    assert_eq!(replay[0]["result"]["isError"], false);
    let replay_content = response_content(&replay[0]);
    assert_eq!(replay_content["jobReference"], job_id);
    assert_eq!(replay_content["idempotentReplay"], true);
    assert_eq!(
        writer.calls.load(Ordering::SeqCst),
        1,
        "same request ID and canonical draft must reuse verified persisted prompt/lyrics"
    );
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());

    let changed_description = call("different expert intent", "writer-a");
    assert_eq!(changed_description[0]["result"]["isError"], true);
    assert_eq!(
        response_content(&changed_description[0])["code"],
        "ARRANGEMENT_DISPATCH_CONFLICT"
    );
    let changed_provider = call("durable expert intent", "writer-b");
    assert_eq!(changed_provider[0]["result"]["isError"], true);
    assert_eq!(
        response_content(&changed_provider[0])["code"],
        "ARRANGEMENT_DISPATCH_CONFLICT"
    );
    assert_eq!(
        writer.calls.load(Ordering::SeqCst),
        1,
        "any same-ID draft/provider mismatch must conflict before network"
    );
    wait_for_job_terminal(&server, &job_id);

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn expert_default_provider_identity_is_a_durable_private_record_fact() {
    let writer = Arc::new(CountingPromptWriter {
        calls: AtomicUsize::new(0),
    });
    let (server, requests, output_directory, project_id) =
        test_server_with_expert_writer(writer.clone());
    let request_id = "music-request-v2-0123456789abcdf8";
    let response = call_tool(
        &server,
        "submit_expert_music_v2",
        json!({
            "request": music_request(&project_id, request_id, "durable default provider provenance")
        }),
    );
    assert_eq!(
        response["code"],
        Value::Null,
        "expert submit must not return an error"
    );
    let job_id = response["jobReference"]
        .as_str()
        .expect("expert job reference")
        .to_owned();
    let record = serde_json::from_slice::<Value>(
        &fs::read(
            output_directory
                .join("project")
                .join("project-document.json"),
        )
        .expect("persisted ProjectDocument"),
    )
    .expect("ProjectDocument JSON");
    let persisted_provider = record["extensions"]["timbre.music-arrangement"]["records"]
        [request_id]["internal_submission"]["resolved_prompt_provider_id"]
        .clone();
    assert_eq!(writer.calls.load(Ordering::SeqCst), 1);
    requests
        .recv_timeout(Duration::from_secs(2))
        .expect("expert default provider dispatches one engine job");
    wait_for_job_terminal(&server, &job_id);

    drop(server);
    cleanup_test_directory(output_directory);
    assert_eq!(
        persisted_provider,
        json!("writer-a"),
        "the actual default provider, not caller None, must be stored privately"
    );
}

#[test]
fn vocal_prompt_writer_missing_or_sentinel_lyrics_never_persist_or_dispatch() {
    for (request_suffix, label, writer_response) in [
        (
            "da1",
            "null",
            r#"{"prompt":"vocal execution prompt","lyrics":null}"#,
        ),
        (
            "da2",
            "empty",
            r#"{"prompt":"vocal execution prompt","lyrics":""}"#,
        ),
        (
            "da3",
            "whitespace",
            r#"{"prompt":"vocal execution prompt","lyrics":"  \t\n"}"#,
        ),
        (
            "da4",
            "sentinel",
            r#"{"prompt":"vocal execution prompt","lyrics":"[Instrumental]"}"#,
        ),
    ] {
        let writer = Arc::new(FixedPromptWriter {
            calls: AtomicUsize::new(0),
            response: writer_response.to_owned(),
        });
        let (server, requests, test_directory, project_id) =
            test_server_with_prompt_writer(writer.clone(), Arc::new(SingleAiProviderStore));
        let project_document = test_directory.join("project").join("project-document.json");
        let document_before = fs::read(&project_document).expect("initialized ProjectDocument");

        let response = call_tool(
            &server,
            "submit_expert_music_v2",
            json!({
                "request": vocal_music_request(
                    &project_id,
                    &format!("music-request-v2-0123456789abc{request_suffix}"),
                    "vocal Prompt Writer must supply durable lyrics"
                )
            }),
        );
        assert_eq!(response["code"], "ARRANGEMENT_PLAN_INVALID");
        assert_eq!(writer.calls.load(Ordering::SeqCst), 1);
        assert!(
            call_empty_tool(&server, "list_music_candidates_v2")
                .as_array()
                .is_some_and(Vec::is_empty),
            "{label}: invalid final lyrics must not create a candidate or outbox"
        );
        assert!(
            call_empty_tool(&server, "list_jobs")
                .as_array()
                .is_some_and(Vec::is_empty),
            "{label}: invalid final lyrics must not create a generation ledger job"
        );
        assert!(
            requests.recv_timeout(Duration::from_millis(50)).is_err(),
            "{label}: invalid final lyrics must not reach the engine"
        );
        assert_eq!(
            fs::read(&project_document).expect("ProjectDocument after rejection"),
            document_before,
            "{label}: invalid final lyrics must not advance the ProjectDocument"
        );

        drop(server);
        cleanup_test_directory(test_directory);
    }
}

#[test]
fn expert_none_replay_uses_the_durable_provider_before_any_new_default_lookup() {
    let writer = Arc::new(CountingPromptWriter {
        calls: AtomicUsize::new(0),
    });
    let providers = Arc::new(MutableAiProviderStore::new(vec![
        test_provider("writer-a", true),
        test_provider("writer-b", false),
    ]));
    let (server, requests, test_directory, project_id) =
        test_server_with_prompt_writer(writer.clone(), providers.clone());
    let request_id = "music-request-v2-0123456789abcdf9";
    let arguments = json!({
        "request": music_request(&project_id, request_id, "durable default replay")
    });

    let first = call_tool(&server, "submit_expert_music_v2", arguments.clone());
    assert_eq!(first["code"], Value::Null);
    let job_id = first["jobReference"]
        .as_str()
        .expect("first expert job reference")
        .to_owned();
    assert_eq!(writer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(providers.loads.load(Ordering::SeqCst), 1);
    requests
        .recv_timeout(Duration::from_secs(2))
        .expect("first expert request reaches the engine");
    wait_for_job_terminal(&server, &job_id);

    providers.set_default("writer-b");
    let replay = call_tool(&server, "submit_expert_music_v2", arguments);
    assert_eq!(replay["code"], Value::Null);
    assert_eq!(replay["jobReference"], job_id);
    assert_eq!(replay["idempotentReplay"], true);
    assert_eq!(writer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        providers.loads.load(Ordering::SeqCst),
        1,
        "caller None replay must use the persisted resolved provider before consulting a new default"
    );
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());

    let changed_provider = call_tool(
        &server,
        "submit_expert_music_v2",
        json!({
            "request": music_request(&project_id, request_id, "durable default replay"),
            "providerId": "writer-b"
        }),
    );
    assert_eq!(changed_provider["code"], "ARRANGEMENT_DISPATCH_CONFLICT");
    assert_eq!(writer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(providers.loads.load(Ordering::SeqCst), 1);

    drop(server);
    cleanup_test_directory(test_directory);
}

#[test]
fn blocked_v2_routes_never_write_a_candidate_or_dispatch_an_engine_job() {
    let (server, requests, output_directory, project_id) = test_server();
    let project_document = output_directory
        .parent()
        .expect("test root")
        .join("project")
        .join("project-document.json");
    assert!(
        !project_document.exists(),
        "the isolated document has not been persisted before this side-effect test"
    );
    let preview = call_tool(
        &server,
        "preview_music_arrangement_v2",
        music_request(
            &project_id,
            "music-request-v2-0123456789abcdf0",
            "preview a valid route target",
        ),
    );
    let section_id = preview["sections"][0]["sectionId"]
        .as_str()
        .expect("preview section id")
        .to_owned();

    let mut simple = music_request(
        &project_id,
        "music-request-v2-0123456789abcdf1",
        "blocked simple",
    );
    simple["productMode"] = json!("simple");
    simple["qualityPolicy"] = json!("arrangement_guarded");

    let mut advanced = music_request(
        &project_id,
        "music-request-v2-0123456789abcdf2",
        "blocked advanced",
    );
    advanced["productMode"] = json!("advanced");
    advanced["qualityPolicy"] = json!("arrangement_guarded");
    advanced["advancedControls"] = json!({
        "steps": 64,
        "guidanceMilli": 8000,
        "bpm": 112,
        "keySignature": { "tonic": "C", "mode": "major" },
        "timeSignature": { "numerator": 4, "denominator": 4 },
        "lmThinking": false
    });

    let mut expert_guarded = music_request(
        &project_id,
        "music-request-v2-0123456789abcdf3",
        "blocked expert guarded",
    );
    expert_guarded["qualityPolicy"] = json!("arrangement_guarded");

    let mut expert_section = music_request(
        &project_id,
        "music-request-v2-0123456789abcdf4",
        "blocked expert section",
    );
    expert_section["renderScope"] = json!("section");
    expert_section["renderTarget"] = json!({ "sectionId": section_id, "role": null });

    let mut expert_layer = music_request(
        &project_id,
        "music-request-v2-0123456789abcdf5",
        "blocked expert layer",
    );
    expert_layer["renderScope"] = json!("layer");
    expert_layer["renderTarget"] = json!({ "sectionId": section_id, "role": "rhythm" });

    for (index, (request, expected_route)) in [
        (simple, "popular_music_arranger_guarded_full_song_v1"),
        (advanced, "popular_music_arranger_guarded_full_song_v1"),
        (
            expert_guarded,
            "popular_music_arranger_guarded_full_song_v1",
        ),
        (expert_section, "ace_section_candidate_v1"),
        (expert_layer, "ace_layer_candidate_v1"),
    ]
    .into_iter()
    .enumerate()
    {
        let responses = run_frames(
            &server,
            &format!(
                "{}\n",
                json!({
                    "jsonrpc": "2.0",
                    "id": format!("blocked-route-{index}"),
                    "method": "tools/call",
                    "params": { "name": "submit_music_v2", "arguments": { "request": request } }
                })
            ),
        );
        assert_eq!(responses[0]["result"]["isError"], true);
        let error = response_content(&responses[0]);
        assert_eq!(
            error["code"], "ARRANGEMENT_ROUTE_UNAVAILABLE",
            "blocked route case {index} returned {error}"
        );
        assert_eq!(error["route"], expected_route);
        assert!(
            error["guidance"]
                .as_str()
                .is_some_and(|value| !value.is_empty())
        );
    }

    let mut expert_network_blocked = music_request(
        &project_id,
        "music-request-v2-0123456789abcdf6",
        "blocked expert network",
    );
    expert_network_blocked["qualityPolicy"] = json!("arrangement_guarded");
    let expert_blocked = run_frames(
        &server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": "blocked-expert-before-writer",
                "method": "tools/call",
                "params": {
                    "name": "submit_expert_music_v2",
                    "arguments": {
                        "request": expert_network_blocked,
                        "providerId": "writer-that-must-not-be-read"
                    }
                }
            })
        ),
    );
    assert_eq!(expert_blocked[0]["result"]["isError"], true);
    // The harness writer panics on every invocation. This route error therefore demonstrates
    // that unavailable Expert requests stop before provider resolution or Prompt Writer I/O.
    assert_eq!(
        response_content(&expert_blocked[0])["code"],
        "ARRANGEMENT_ROUTE_UNAVAILABLE"
    );

    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());
    assert!(
        call_empty_tool(&server, "list_music_candidates_v2")
            .as_array()
            .is_some_and(Vec::is_empty),
        "every blocked route must leave the durable candidate aggregate unchanged"
    );
    assert!(
        !project_document.exists(),
        "blocked routes must not create a ProjectDocument, pending outbox, or revised aggregate"
    );

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn stdio_music_v2_pressure_fifty_rounds_by_eight_threads_is_idempotent_and_cleans_up() {
    let (server, requests, output_directory, project_id) = test_server();
    let server = Arc::new(server);
    let request_id = "music-request-v2-00000000000000f0".to_owned();
    let mut logical_job_id = None;
    for round in 0_u64..50 {
        let barrier = Arc::new(Barrier::new(8));
        let mut calls = Vec::new();
        for worker in 0..8 {
            let server = Arc::clone(&server);
            let barrier = Arc::clone(&barrier);
            let project_id = project_id.clone();
            let request_id = request_id.clone();
            calls.push(thread::spawn(move || {
                barrier.wait();
                let responses = run_frames(
                    server.as_ref(),
                    &format!(
                        "{}\n",
                        json!({
                            "jsonrpc": "2.0",
                            "id": format!("pressure-{round}-{worker}"),
                            "method": "tools/call",
                            "params": {
                                "name": "submit_music_v2",
                                "arguments": {
                                    "request": music_request(&project_id, &request_id, "parallel candidate")
                                }
                            }
                        })
                    ),
                );
                assert_eq!(responses.len(), 1);
                assert_eq!(responses[0]["result"]["isError"], false, "round {round}, worker {worker}");
                response_content(&responses[0])["jobReference"]
                    .as_str()
                    .expect("accepted job reference")
                    .to_owned()
            }));
        }
        let job_ids = calls
            .into_iter()
            .map(|call| call.join().expect("pressure worker must not panic"))
            .collect::<Vec<_>>();
        assert!(
            job_ids.iter().all(|job_id| job_id == &job_ids[0]),
            "every same-ID submission in round {round} must receive one logical job"
        );
        if round == 0 {
            requests
                .recv_timeout(Duration::from_secs(2))
                .expect("first pressure round must dispatch one engine job");
            wait_for_job_terminal(server.as_ref(), &job_ids[0]);
            logical_job_id = Some(job_ids[0].clone());
        } else {
            assert_eq!(
                logical_job_id.as_deref(),
                Some(job_ids[0].as_str()),
                "later pressure rounds must replay the original durable logical job"
            );
        }
    }
    assert!(
        requests.recv_timeout(Duration::from_millis(50)).is_err(),
        "50x8 pressure replay dispatched a duplicate engine job"
    );

    drop(server);
    cleanup_test_directory(output_directory);
}

#[test]
fn unreadable_music_pack_keeps_sound_effect_capability_visible_and_uses_io_error() {
    let (server, requests, output_directory, project_id) =
        test_server_with_model_runtime(Arc::new(UnreadableMusicModelRuntime));

    let overview = call_empty_tool(&server, "get_model_runtime_overview");
    assert_eq!(overview["musicReady"], false);
    assert_eq!(overview["soundEffectsReady"], true);
    assert_eq!(overview["packs"][0]["status"], "invalid");
    assert_eq!(overview["packs"][1]["status"], "installed");

    let capabilities = call_empty_tool(&server, "get_capabilities");
    assert_eq!(capabilities["modelRuntime"]["musicReady"], false);
    assert_eq!(
        capabilities["generation"]["music"]["routeReadiness"]["genericAceSingleMixSubstrate"]["status"],
        "blocked"
    );
    assert_eq!(capabilities["modelRuntime"]["soundEffectsReady"], true);
    assert_eq!(
        capabilities["modelRuntime"]["packs"][1]["status"],
        "installed"
    );

    let responses = run_frames(
        &server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": "unreadable-music-pack",
                "method": "tools/call",
                "params": {
                    "name": "submit_music_v2",
                    "arguments": {
                        "request": music_request(&project_id, "music-request-v2-0123456789abcdeb", "warm strings")
                    }
                }
            })
        ),
    );

    assert_eq!(responses[0]["result"]["isError"], true);
    assert_eq!(
        response_content(&responses[0])["code"],
        "MODELPACK_IO_ERROR"
    );
    assert!(requests.recv_timeout(Duration::from_millis(50)).is_err());
    assert!(
        call_empty_tool(&server, "list_jobs")
            .as_array()
            .is_some_and(Vec::is_empty),
        "I/O admission failure must not create a job ledger entry"
    );

    drop(server);
    cleanup_test_directory(output_directory);
}

fn test_server() -> (
    McpServer,
    mpsc::Receiver<GenerationEngineRequest>,
    std::path::PathBuf,
    String,
) {
    test_server_with_model_runtime(Arc::new(ReadyModelRuntime))
}

fn test_server_with_model_runtime(
    model_runtime: Arc<dyn ModelRuntimePort>,
) -> (
    McpServer,
    mpsc::Receiver<GenerationEngineRequest>,
    std::path::PathBuf,
    String,
) {
    let (sender, receiver) = mpsc::channel();
    let test_directory = create_test_directory();
    let output_directory = test_directory.join("generated");
    fs::create_dir_all(&output_directory).expect("create test output directory");
    let store = Arc::new(ProjectDocumentStore::new(
        test_directory.join("project").join("project-document.json"),
    ));
    let project_id = store
        .load()
        .expect("initialize test ProjectDocument")
        .document()
        .project_id()
        .as_str()
        .to_owned();
    let pre_spawn_registry = Arc::new(MusicArrangementPreSpawnAdmissionRegistry::default());
    let generation_service = GenerationService::new_with_music_arrangement_pre_spawn(
        Arc::new(RecordingEngine { requests: sender }),
        &output_directory,
        store.clone(),
        model_runtime.clone(),
        pre_spawn_registry.clone(),
    )
    .expect("generation service");
    let waveform_service = WaveformService::new(Arc::new(PcmWavPeakReader));
    let music_prepare_and_submit = PrepareAndSubmitMusicGeneration::new(
        store,
        ArrangementCompiler::default(),
        Arc::new(LocalAttemptIdentityGenerator::default()),
        Arc::new(SystemMusicArrangementClock),
        test_execution_admission(),
        Arc::new(GenerationServiceMusicArrangementDispatcher::new(
            generation_service.clone(),
        )),
    );
    pre_spawn_registry
        .install(Arc::new(music_prepare_and_submit.clone()))
        .expect("install test pre-spawn authority");
    let music_entry = MusicGenerationEntryService::new(
        ArrangementCompiler::default(),
        music_prepare_and_submit,
        model_runtime.clone(),
        AiProviderService::new(Arc::new(EmptyAiProviderStore)),
        ExpertGenerationService::new(Arc::new(UnusedPromptWriter)),
        Arc::new(NoExternalMusicArrangementDeliveryAdmission),
    );
    let server = McpServer::new_with_music_entry(
        AppService::new(),
        generation_service,
        waveform_service,
        model_runtime,
        music_entry,
    );
    (server, receiver, test_directory, project_id)
}

fn test_server_with_expert_writer(
    writer: Arc<CountingPromptWriter>,
) -> (
    McpServer,
    mpsc::Receiver<GenerationEngineRequest>,
    std::path::PathBuf,
    String,
) {
    test_server_with_prompt_writer(writer, Arc::new(SingleAiProviderStore))
}

fn test_server_with_prompt_writer(
    writer: Arc<dyn PromptWriterPort>,
    ai_provider_store: Arc<dyn AiProviderStorePort>,
) -> (
    McpServer,
    mpsc::Receiver<GenerationEngineRequest>,
    std::path::PathBuf,
    String,
) {
    let (sender, receiver) = mpsc::channel();
    let test_directory = create_test_directory();
    let output_directory = test_directory.join("generated");
    fs::create_dir_all(&output_directory).expect("create test output directory");
    let store = Arc::new(ProjectDocumentStore::new(
        test_directory.join("project").join("project-document.json"),
    ));
    let project_id = store
        .load()
        .expect("initialize test ProjectDocument")
        .document()
        .project_id()
        .as_str()
        .to_owned();
    let model_runtime: Arc<dyn ModelRuntimePort> = Arc::new(ReadyModelRuntime);
    let pre_spawn_registry = Arc::new(MusicArrangementPreSpawnAdmissionRegistry::default());
    let generation_service = GenerationService::new_with_music_arrangement_pre_spawn(
        Arc::new(RecordingEngine { requests: sender }),
        &output_directory,
        store.clone(),
        model_runtime.clone(),
        pre_spawn_registry.clone(),
    )
    .expect("generation service");
    let waveform_service = WaveformService::new(Arc::new(PcmWavPeakReader));
    let music_prepare_and_submit = PrepareAndSubmitMusicGeneration::new(
        store,
        ArrangementCompiler::default(),
        Arc::new(LocalAttemptIdentityGenerator::default()),
        Arc::new(SystemMusicArrangementClock),
        test_execution_admission(),
        Arc::new(GenerationServiceMusicArrangementDispatcher::new(
            generation_service.clone(),
        )),
    );
    pre_spawn_registry
        .install(Arc::new(music_prepare_and_submit.clone()))
        .expect("install test pre-spawn authority");
    let music_entry = MusicGenerationEntryService::new(
        ArrangementCompiler::default(),
        music_prepare_and_submit,
        model_runtime.clone(),
        AiProviderService::new(ai_provider_store),
        ExpertGenerationService::new(writer),
        Arc::new(NoExternalMusicArrangementDeliveryAdmission),
    );
    (
        McpServer::new_with_music_entry(
            AppService::new(),
            generation_service,
            waveform_service,
            model_runtime,
            music_entry,
        ),
        receiver,
        test_directory,
        project_id,
    )
}

fn music_request(project_id: &str, request_id: &str, description: &str) -> Value {
    json!({
        "schemaVersion": "2.0.0",
        "requestId": request_id,
        "projectId": project_id,
        "productMode": "expert",
        "styleProfileId": "rock-balanced-v1",
        "qualityPolicy": "candidate_only",
        "renderScope": "full_song",
        "renderTarget": null,
        "densityProfileId": "balanced-v1",
        "intentionalMinimalReason": null,
        "vocalPerformance": {
            "presence": "instrumental",
            "delivery": null,
            "foregroundPriority": "none"
        },
        "advancedControls": null,
        "arrangementContractVersion": "1.0.0",
        "durationFrames": 480000,
        "description": description,
        "lyrics": null,
        "referenceUse": { "assetId": null, "scope": "none" },
        "parentCandidateSha256": null
    })
}

fn vocal_music_request(project_id: &str, request_id: &str, description: &str) -> Value {
    let mut request = music_request(project_id, request_id, description);
    request["vocalPerformance"] = json!({
        "presence": "lead_vocal",
        "delivery": "restrained",
        "foregroundPriority": "high"
    });
    request
}

fn test_provider(id: &str, is_default: bool) -> AiProvider {
    AiProvider {
        id: id.to_owned(),
        name: format!("Provider {id}"),
        provider_type: AiProviderType::OpenAiCompatible,
        api_key: "test-key".to_owned(),
        base_url: "https://example.invalid/v1".to_owned(),
        model: "test-writer".to_owned(),
        is_default,
    }
}

fn create_test_directory() -> std::path::PathBuf {
    for _ in 0..10_000 {
        let candidate = std::env::temp_dir().join(format!(
            "timbre-mcp-server-{}-{}",
            std::process::id(),
            TEST_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => return candidate,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!(
                "atomically claim isolated MCP test directory {}: {error}",
                candidate.display()
            ),
        }
    }
    panic!("exhausted isolated MCP test directory candidates");
}

fn cleanup_test_directory(path: std::path::PathBuf) {
    let mut last_error = None;
    for _ in 0..100 {
        match fs::remove_dir_all(&path) {
            Ok(()) => return,
            Err(error) if error.kind() == ErrorKind::NotFound => return,
            Err(error) => {
                last_error = Some(error);
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
    panic!(
        "remove owned MCP test directory {} after dispatcher shutdown: {}",
        path.display(),
        last_error.expect("cleanup loop stores the last error")
    );
}

fn run_frames(server: &McpServer, input: &str) -> Vec<Value> {
    let mut output = Vec::new();
    server
        .run(Cursor::new(input.as_bytes()), &mut output)
        .expect("run stdio protocol");
    String::from_utf8(output)
        .expect("UTF-8 protocol output")
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON-RPC response"))
        .collect()
}

fn response_content(response: &Value) -> Value {
    let text: Value = serde_json::from_str(
        response["result"]["content"][0]["text"]
            .as_str()
            .expect("text tool content"),
    )
    .expect("JSON tool content");
    assert_eq!(response["result"]["structuredContent"], text);
    text
}

fn call_empty_tool(server: &McpServer, name: &str) -> Value {
    call_tool(server, name, json!({}))
}

fn call_tool(server: &McpServer, name: &str, arguments: Value) -> Value {
    let responses = run_frames(
        server,
        &format!(
            "{}\n",
            json!({
                "jsonrpc": "2.0",
                "id": name,
                "method": "tools/call",
                "params": { "name": name, "arguments": arguments }
            })
        ),
    );
    response_content(&responses[0])
}

fn wait_for_job_terminal(server: &McpServer, job_id: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        let state = call_tool(server, "get_job", json!({ "jobId": job_id }));
        match state["status"].as_str() {
            Some("succeeded" | "failed" | "cancelled") => return,
            Some("queued" | "running") => {}
            other => panic!("unexpected job status while waiting for {job_id}: {other:?}"),
        }
        assert!(
            std::time::Instant::now() < deadline,
            "job {job_id} did not reach a terminal state"
        );
        thread::sleep(Duration::from_millis(5));
    }
}
