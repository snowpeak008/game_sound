#![doc = "Minimal stdio MCP adapter for Timbre application use cases."]
#![recursion_limit = "256"]

use std::{
    error::Error,
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::Arc,
};

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use timbre_application::{
    AdvancedControls, AiProviderError, AiProviderService, AppInfoError, AppService,
    ArrangementCompiler, ArrangementRole, CONTROLLER_OUTPUT_ROOT_ID, DensityProfileId,
    ExpertGenerationError, ExpertGenerationService, GenerationError, GenerationJobKind,
    GenerationService, JobId, JobState, JobStatus, KeyMode, KeySignature,
    LocalAttemptIdentityGenerator, ModelRuntimeError, ModelRuntimePort,
    MusicArrangementDeliveryConflictPolicyV1, MusicArrangementDeliveryV1, MusicArrangementError,
    MusicArrangementOrchestrationContextV1, MusicArrangementPreSpawnAdmissionRegistry,
    MusicExecutionAdmissionService, MusicGenerationEntryError, MusicGenerationEntryService,
    MusicGenerationRequestV2, MusicRouteOverviewEntryV1, MusicRouteOverviewPort,
    MusicRouteOverviewService, MusicRouteOverviewV1, PrepareAndSubmitMusicGeneration, ProductMode,
    QualityPolicy, ReferenceScope, ReferenceUse, RenderScope, RenderTarget,
    SfxCandidateReviewError, SfxCandidateReviewService, SfxCategory, SfxDesignConstraints,
    SfxDesignIntent, SfxLayerRole, SfxMusicPolicy, SfxProductionEntryError,
    SfxProductionEntryService, SfxProductionIntentV1, SfxProductionMasteringProfile,
    SfxProductionRequestV1, SfxProviderPlanningFailure, SfxQualificationPreparationService,
    SfxSpeechPolicy, SfxStageAPreparationV1, SfxTemporalIntent, SfxUseCase, StyleProfileId,
    SystemMusicArrangementClock, SystemSfxReviewClock, TimeSignature, Tonic,
    UnavailableMusicRouteOverview, VocalDelivery, VocalForegroundPriority, VocalPerformance,
    VocalPresence, WaveformError, WaveformService,
};
use timbre_infrastructure::{
    ai_client::ReqwestPromptWriter,
    ai_provider_store::{AiProviderStore, ai_provider_path},
    arrangement_route_resolver::ModelPackArrangementRouteResolver,
    artifact_delivery::FilesystemArtifactDelivery,
    generation_engine::{PythonGenerationEngineAdapter, PythonGenerationEngineConfig},
    model_pack::ModelPackTrustCatalog,
    model_runtime::ModelRuntimeInspector,
    music_arrangement_dispatcher::{
        GenerationServiceMusicArrangementDispatcher, RegisteredMusicArrangementDeliveryAdmission,
    },
    project_document_store::{ProjectDocumentStore, project_document_path},
    reference_use_policy::{FilesystemReferenceUsePolicy, UnavailableReferenceRightsResolver},
    runtime::{RuntimeInstanceGuard, RuntimePaths},
    sfx_provider_adapter::VerifiedSfxProviderPlanningAdapter,
    sfx_technical_qa::SfxOfflineTechnicalQaAdapter,
    waveform::{CachedWavPeakReader, PcmWavPeakReader},
};

const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";
const SERVER_NAME: &str = "timbre-mcp-server";
const ORCHESTRATION_API_VERSION: &str = "2.0";

/// The services shared by the MCP protocol adapter.
pub struct McpServer {
    app_service: AppService,
    generation_service: GenerationService,
    waveform_service: WaveformService,
    ai_provider_service: Option<AiProviderService>,
    music_generation_entry_service: Option<MusicGenerationEntryService>,
    sfx_production_entry_service: Option<SfxProductionEntryService>,
    sfx_candidate_review_service: Option<SfxCandidateReviewService>,
    music_route_overview: Arc<dyn MusicRouteOverviewPort>,
    model_runtime: Arc<dyn ModelRuntimePort>,
    controller_root_ids: Vec<String>,
    _runtime_guard: Option<RuntimeInstanceGuard>,
}

impl std::fmt::Debug for McpServer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("McpServer")
            .field("app_service", &self.app_service)
            .field("generation_service", &self.generation_service)
            .field("waveform_service", &self.waveform_service)
            .field("ai_provider_service", &self.ai_provider_service)
            .field(
                "music_generation_entry_service",
                &self.music_generation_entry_service,
            )
            .field(
                "sfx_production_entry_service",
                &self.sfx_production_entry_service,
            )
            .field(
                "sfx_candidate_review_service",
                &self.sfx_candidate_review_service,
            )
            .field("controller_root_ids", &self.controller_root_ids)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyArguments {}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JobArguments {
    job_id: JobId,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WaveformArguments {
    job_id: JobId,
    buckets: u32,
}

fn required_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

/// Explicit MCP camelCase v2 request DTO. It is mapped into the snake_case application request
/// before the sole entry facade sees it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpMusicGenerationRequestV2 {
    schema_version: String,
    request_id: String,
    project_id: String,
    product_mode: ProductMode,
    style_profile_id: StyleProfileId,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    #[serde(deserialize_with = "required_nullable")]
    render_target: Option<McpRenderTarget>,
    density_profile_id: DensityProfileId,
    #[serde(deserialize_with = "required_nullable")]
    intentional_minimal_reason: Option<String>,
    vocal_performance: McpVocalPerformance,
    #[serde(deserialize_with = "required_nullable")]
    advanced_controls: Option<McpAdvancedControls>,
    arrangement_contract_version: String,
    duration_frames: u64,
    description: String,
    #[serde(deserialize_with = "required_nullable")]
    lyrics: Option<String>,
    reference_use: McpReferenceUse,
    #[serde(deserialize_with = "required_nullable")]
    parent_candidate_sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpRenderTarget {
    section_id: String,
    #[serde(deserialize_with = "required_nullable")]
    role: Option<ArrangementRole>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpVocalPerformance {
    presence: VocalPresence,
    #[serde(deserialize_with = "required_nullable")]
    delivery: Option<VocalDelivery>,
    foreground_priority: VocalForegroundPriority,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpAdvancedControls {
    steps: u16,
    guidance_milli: u32,
    #[serde(deserialize_with = "required_nullable")]
    bpm: Option<u16>,
    #[serde(deserialize_with = "required_nullable")]
    key_signature: Option<McpKeySignature>,
    time_signature: McpTimeSignature,
    lm_thinking: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpKeySignature {
    tonic: Tonic,
    mode: KeyMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpTimeSignature {
    numerator: u8,
    denominator: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpReferenceUse {
    #[serde(deserialize_with = "required_nullable")]
    asset_id: Option<String>,
    scope: ReferenceScope,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpMusicSubmissionV2 {
    request: McpMusicGenerationRequestV2,
    #[serde(default)]
    context: Option<McpMusicOrchestrationContextV1>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpExpertMusicSubmissionV2 {
    request: McpMusicGenerationRequestV2,
    #[serde(default)]
    provider_id: Option<String>,
    #[serde(default)]
    context: Option<McpMusicOrchestrationContextV1>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpMusicOrchestrationContextV1 {
    #[serde(deserialize_with = "required_nullable")]
    workflow_id: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    delivery: Option<McpMusicDeliveryV1>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpMusicDeliveryV1 {
    root_id: String,
    relative_path: String,
    conflict_policy: MusicArrangementDeliveryConflictPolicyV1,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpSfxProductionRequestV1 {
    schema_version: String,
    request_id: String,
    #[serde(deserialize_with = "required_nullable")]
    workflow_id: Option<String>,
    candidate_count: u8,
    intent: McpSfxProductionIntentV1,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpSfxProductionIntentV1 {
    schema_version: String,
    intent_id: String,
    event_key: String,
    locale: timbre_application::SfxIntentLocale,
    category: SfxCategory,
    use_case: SfxUseCase,
    design: McpSfxDesignIntent,
    constraints: McpSfxDesignConstraints,
    layer_roles: Vec<SfxLayerRole>,
    mastering_profile: SfxProductionMasteringProfile,
    human_review_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpSfxDesignIntent {
    source: String,
    action: String,
    object: String,
    materials: Vec<String>,
    #[serde(deserialize_with = "required_nullable")]
    energy_character: Option<String>,
    temporal: McpSfxTemporalIntent,
    perspective: String,
    space: String,
    desired_timbre: Vec<String>,
    recognition_cues: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpSfxTemporalIntent {
    onset: String,
    body: String,
    tail: String,
    target_ms: u32,
    r#loop: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpSfxDesignConstraints {
    forbidden_artifacts: Vec<String>,
    speech: SfxSpeechPolicy,
    music: SfxMusicPolicy,
}

impl From<McpSfxProductionRequestV1> for SfxProductionRequestV1 {
    fn from(value: McpSfxProductionRequestV1) -> Self {
        Self {
            schema_version: value.schema_version,
            request_id: value.request_id,
            workflow_id: value.workflow_id,
            candidate_count: value.candidate_count,
            intent: SfxProductionIntentV1 {
                schema_version: value.intent.schema_version,
                intent_id: value.intent.intent_id,
                event_key: value.intent.event_key,
                locale: value.intent.locale,
                category: value.intent.category,
                use_case: value.intent.use_case,
                design: SfxDesignIntent {
                    source: value.intent.design.source,
                    action: value.intent.design.action,
                    object: value.intent.design.object,
                    materials: value.intent.design.materials,
                    energy_character: value.intent.design.energy_character,
                    temporal: SfxTemporalIntent {
                        onset: value.intent.design.temporal.onset,
                        body: value.intent.design.temporal.body,
                        tail: value.intent.design.temporal.tail,
                        target_ms: value.intent.design.temporal.target_ms,
                        r#loop: value.intent.design.temporal.r#loop,
                    },
                    perspective: value.intent.design.perspective,
                    space: value.intent.design.space,
                    desired_timbre: value.intent.design.desired_timbre,
                    recognition_cues: value.intent.design.recognition_cues,
                },
                constraints: SfxDesignConstraints {
                    forbidden_artifacts: value.intent.constraints.forbidden_artifacts,
                    speech: value.intent.constraints.speech,
                    music: value.intent.constraints.music,
                },
                layer_roles: value.intent.layer_roles,
                mastering_profile: value.intent.mastering_profile,
                human_review_required: value.intent.human_review_required,
            },
        }
    }
}

impl TryFrom<McpMusicGenerationRequestV2> for MusicGenerationRequestV2 {
    type Error = MusicArrangementError;

    fn try_from(value: McpMusicGenerationRequestV2) -> Result<Self, Self::Error> {
        Ok(Self {
            schema_version: value.schema_version,
            request_id: value.request_id,
            project_id: value.project_id,
            product_mode: value.product_mode,
            style_profile_id: value.style_profile_id,
            quality_policy: value.quality_policy,
            render_scope: value.render_scope,
            render_target: value.render_target.map(|target| RenderTarget {
                section_id: target.section_id,
                role: target.role,
            }),
            density_profile_id: value.density_profile_id,
            intentional_minimal_reason: value.intentional_minimal_reason,
            vocal_performance: VocalPerformance {
                presence: value.vocal_performance.presence,
                delivery: value.vocal_performance.delivery,
                foreground_priority: value.vocal_performance.foreground_priority,
            },
            advanced_controls: value.advanced_controls.map(|controls| AdvancedControls {
                steps: controls.steps,
                guidance_milli: controls.guidance_milli,
                bpm: controls.bpm,
                key_signature: controls.key_signature.map(|key| KeySignature {
                    tonic: key.tonic,
                    mode: key.mode,
                }),
                time_signature: TimeSignature {
                    numerator: controls.time_signature.numerator,
                    denominator: controls.time_signature.denominator,
                },
                lm_thinking: controls.lm_thinking,
            }),
            arrangement_contract_version: value.arrangement_contract_version,
            duration_frames: value.duration_frames,
            description: value.description,
            lyrics: value.lyrics,
            reference_use: ReferenceUse {
                asset_id: value.reference_use.asset_id,
                scope: value.reference_use.scope,
            },
            parent_candidate_sha256: value.parent_candidate_sha256,
        })
    }
}

impl TryFrom<McpMusicOrchestrationContextV1> for MusicArrangementOrchestrationContextV1 {
    type Error = MusicArrangementError;

    fn try_from(value: McpMusicOrchestrationContextV1) -> Result<Self, Self::Error> {
        let delivery = value
            .delivery
            .map(|delivery| {
                MusicArrangementDeliveryV1::new(
                    delivery.root_id,
                    delivery.relative_path,
                    delivery.conflict_policy,
                )
            })
            .transpose()?;
        MusicArrangementOrchestrationContextV1::new(value.workflow_id, delivery)
    }
}

#[derive(Debug)]
struct ToolFailure {
    code: String,
    message: String,
    model_runtime: Option<ModelRuntimeError>,
    profile_id: Option<StyleProfileId>,
    route: Option<String>,
    quality_policy: Option<QualityPolicy>,
    render_scope: Option<RenderScope>,
    guidance: Option<String>,
}

impl ToolFailure {
    fn generic(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            model_runtime: None,
            profile_id: None,
            route: None,
            quality_policy: None,
            render_scope: None,
            guidance: None,
        }
    }
}

impl McpServer {
    /// Creates an MCP adapter over the same application services used by the GUI.
    #[must_use]
    pub fn new(
        app_service: AppService,
        generation_service: GenerationService,
        waveform_service: WaveformService,
        model_runtime: Arc<dyn ModelRuntimePort>,
    ) -> Self {
        Self {
            app_service,
            generation_service,
            waveform_service,
            ai_provider_service: None,
            music_generation_entry_service: None,
            sfx_production_entry_service: None,
            sfx_candidate_review_service: None,
            music_route_overview: Arc::new(UnavailableMusicRouteOverview),
            model_runtime,
            controller_root_ids: Vec::new(),
            _runtime_guard: None,
        }
    }

    /// Test and embedding constructor for the same already-composed Batch 2 music authority.
    /// Production uses [`Self::production`]; this seam lets protocol tests exercise v2 routing
    /// without constructing a portable runtime or contacting a Prompt Writer.
    #[must_use]
    pub fn new_with_music_entry(
        app_service: AppService,
        generation_service: GenerationService,
        waveform_service: WaveformService,
        model_runtime: Arc<dyn ModelRuntimePort>,
        music_generation_entry_service: MusicGenerationEntryService,
    ) -> Self {
        let mut server = Self::new(
            app_service,
            generation_service,
            waveform_service,
            model_runtime,
        );
        server.music_generation_entry_service = Some(music_generation_entry_service);
        server
    }

    /// Replaces the conservative all-blocked fallback with the same live route resolver used by
    /// the composed music admission service. This is a composition dependency, never an MCP
    /// argument or caller-selectable authority.
    #[must_use]
    pub fn with_music_route_overview(
        mut self,
        music_route_overview: Arc<dyn MusicRouteOverviewPort>,
    ) -> Self {
        self.music_route_overview = music_route_overview;
        self
    }

    /// Builds the production composition root used by the stdio binary.
    ///
    /// # Errors
    ///
    /// Returns an error if the desktop local-data directory cannot be resolved or initialized.
    pub fn production() -> Result<Self, Box<dyn Error>> {
        // No production catalog pin has been published yet. The explicit empty
        // catalog keeps a no-ModelPack installation runnable; signed release
        // composition can use `production_with_model_pack_trust_catalog`.
        Self::production_with_model_pack_trust_catalog(ModelPackTrustCatalog::default())
    }

    /// Builds production services with an injected immutable ModelPack trust catalog.
    ///
    /// # Errors
    ///
    /// Returns an error if the desktop local-data directory cannot be resolved or initialized.
    pub fn production_with_model_pack_trust_catalog(
        model_pack_trust_catalog: ModelPackTrustCatalog,
    ) -> Result<Self, Box<dyn Error>> {
        let runtime_paths =
            RuntimePaths::resolve(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
        Self::production_with_runtime_paths(runtime_paths, model_pack_trust_catalog)
    }

    fn production_with_runtime_paths(
        runtime_paths: RuntimePaths,
        model_pack_trust_catalog: ModelPackTrustCatalog,
    ) -> Result<Self, Box<dyn Error>> {
        let runtime_guard = RuntimeInstanceGuard::acquire(runtime_paths.data_directory())?;
        let data_directory = runtime_paths.data_directory().to_owned();
        let output_directory = data_directory.join("generated");
        std::fs::create_dir_all(&output_directory)?;
        // Construction is lazy: this creates shared state but does not inspect
        // a specific ModelPack, launch a worker, or reserve GPU resources.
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
        let artifact_delivery = Arc::new(FilesystemArtifactDelivery::single(
            CONTROLLER_OUTPUT_ROOT_ID,
            runtime_paths.controller_output_root(),
        )?);
        let controller_root_ids = artifact_delivery.root_ids();
        let pre_spawn_registry = Arc::new(MusicArrangementPreSpawnAdmissionRegistry::default());
        let generation_service =
            GenerationService::with_artifact_delivery_and_music_arrangement_pre_spawn(
                engine,
                output_directory.clone(),
                project_store.clone(),
                model_runtime.clone(),
                artifact_delivery.clone(),
                pre_spawn_registry.clone(),
            )?;
        let waveform_service = WaveformService::new(Arc::new(CachedWavPeakReader::new(
            Arc::new(PcmWavPeakReader),
            data_directory.join("cache").join("peaks"),
        )));
        let ai_provider_service = AiProviderService::new(Arc::new(AiProviderStore::new(
            ai_provider_path(&data_directory),
        )));
        let expert_generation_service =
            ExpertGenerationService::new(Arc::new(ReqwestPromptWriter::new()?));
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
            expert_generation_service,
            Arc::new(RegisteredMusicArrangementDeliveryAdmission::new(
                artifact_delivery,
            )),
        );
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
        let (sfx_technical_qa, sfx_technical_qa_policy) =
            SfxOfflineTechnicalQaAdapter::from_checked_in_profile(&output_directory)?;
        let sfx_technical_qa = Arc::new(sfx_technical_qa);
        let sfx_candidate_review_service = SfxCandidateReviewService::new(
            generation_service.clone(),
            project_store,
            sfx_technical_qa.clone(),
            sfx_technical_qa,
            sfx_technical_qa_policy,
            Arc::new(SystemSfxReviewClock),
        )?;
        sfx_candidate_review_service.list_batches()?;
        Ok(Self {
            app_service: AppService::new(),
            generation_service,
            waveform_service,
            ai_provider_service: Some(ai_provider_service),
            music_generation_entry_service: Some(music_generation_entry_service),
            sfx_production_entry_service: Some(sfx_production_entry_service),
            sfx_candidate_review_service: Some(sfx_candidate_review_service),
            music_route_overview,
            model_runtime,
            controller_root_ids,
            _runtime_guard: Some(runtime_guard),
        })
    }

    /// Runs the newline-delimited JSON-RPC loop until the input reaches EOF.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when stdin cannot be read or stdout cannot be written.
    pub fn run<R: BufRead, W: Write>(&self, reader: R, mut writer: W) -> io::Result<()> {
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<Value>(&line) {
                Ok(request) => self.handle_request(request),
                Err(error) => Some(json_rpc_error(
                    Value::Null,
                    -32700,
                    "Parse error",
                    Some(json!({ "detail": error.to_string() })),
                )),
            };
            if let Some(response) = response {
                serde_json::to_writer(&mut writer, &response)?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    fn handle_request(&self, request: Value) -> Option<Value> {
        let Some(object) = request.as_object() else {
            return Some(json_rpc_error(Value::Null, -32600, "Invalid Request", None));
        };
        let id = object.get("id").cloned();
        if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Some(json_rpc_error(
                id.unwrap_or(Value::Null),
                -32600,
                "Invalid Request",
                None,
            ));
        }
        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return Some(json_rpc_error(
                id.unwrap_or(Value::Null),
                -32600,
                "Invalid Request",
                None,
            ));
        };
        if method == "notifications/initialized" {
            return None;
        }

        let params = object.get("params").cloned().unwrap_or_else(|| json!({}));
        let result = match method {
            "initialize" => Ok(initialize_result(&params)),
            "tools/list" => Ok(json!({ "tools": tool_definitions() })),
            "tools/call" => self.handle_tools_call(params),
            _ => Err((-32601, "Method not found", None)),
        };

        id.map(|id| match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message, data)) => json_rpc_error(id, code, message, data),
        })
    }

    fn handle_tools_call(
        &self,
        params: Value,
    ) -> Result<Value, (i64, &'static str, Option<Value>)> {
        let Some(object) = params.as_object() else {
            return Err((-32602, "Invalid params", None));
        };
        let Some(name) = object.get("name").and_then(Value::as_str) else {
            return Err((-32602, "Invalid params", None));
        };
        let arguments = object
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        Ok(match self.call_tool(name, arguments) {
            Ok(value) => tool_success(value),
            Err(error) => tool_error(error),
        })
    }

    fn call_tool(&self, name: &str, arguments: Value) -> Result<Value, ToolFailure> {
        match name {
            "preview_music_arrangement_v2" => {
                let request = MusicGenerationRequestV2::try_from(decode_arguments::<
                    McpMusicGenerationRequestV2,
                >(arguments)?)
                .map_err(ToolFailure::from)?;
                let preview = self
                    .music_generation_entry_service
                    .as_ref()
                    .ok_or_else(music_entry_service_unavailable)?
                    .preview(&request)
                    .map_err(ToolFailure::from)?;
                Ok(music_preview_json(preview))
            }
            "submit_music_v2" => {
                let submission = decode_arguments::<McpMusicSubmissionV2>(arguments)?;
                let request = MusicGenerationRequestV2::try_from(submission.request)
                    .map_err(ToolFailure::from)?;
                let context = submission
                    .context
                    .map(MusicArrangementOrchestrationContextV1::try_from)
                    .transpose()
                    .map_err(ToolFailure::from)?;
                let result = self
                    .music_generation_entry_service
                    .as_ref()
                    .ok_or_else(music_entry_service_unavailable)?
                    .submit(&request, context)
                    .map_err(ToolFailure::from)?;
                Ok(music_submission_json(result))
            }
            "submit_expert_music_v2" => {
                let submission = decode_arguments::<McpExpertMusicSubmissionV2>(arguments)?;
                let request = MusicGenerationRequestV2::try_from(submission.request)
                    .map_err(ToolFailure::from)?;
                let context = submission
                    .context
                    .map(MusicArrangementOrchestrationContextV1::try_from)
                    .transpose()
                    .map_err(ToolFailure::from)?;
                let result = self
                    .music_generation_entry_service
                    .as_ref()
                    .ok_or_else(music_entry_service_unavailable)?
                    .submit_expert(&request, submission.provider_id.as_deref(), context)
                    .map_err(ToolFailure::from)?;
                Ok(music_submission_json(result))
            }
            "list_music_candidates_v2" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let candidates = self
                    .music_generation_entry_service
                    .as_ref()
                    .ok_or_else(music_entry_service_unavailable)?
                    .list_candidates()
                    .map_err(ToolFailure::from)?;
                Ok(json!(
                    candidates
                        .into_iter()
                        .map(music_candidate_json)
                        .collect::<Vec<_>>()
                ))
            }
            "submit_sfx_production" => {
                let request = decode_arguments::<McpSfxProductionRequestV1>(arguments)?;
                let receipt = self
                    .sfx_production_entry_service
                    .as_ref()
                    .ok_or_else(sfx_production_service_unavailable)?
                    .submit(request.into())
                    .map_err(ToolFailure::from)?;
                Ok(sfx_production_receipt_json(receipt))
            }
            "get_sfx_production_route_overview" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let overview = self
                    .sfx_production_entry_service
                    .as_ref()
                    .ok_or_else(sfx_production_service_unavailable)?
                    .route_overview()
                    .map_err(ToolFailure::from)?;
                Ok(sfx_production_route_overview_json(overview))
            }
            "get_sfx_stage_a_preparation" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let service =
                    SfxQualificationPreparationService::from_embedded_suite().map_err(|error| {
                        ToolFailure::generic("SFX_STAGE_A_PREPARATION_INVALID", error.to_string())
                    })?;
                Ok(sfx_stage_a_preparation_json(
                    service.public_preparation().clone(),
                ))
            }
            "list_sfx_review_batches" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let batches = self
                    .sfx_candidate_review_service
                    .as_ref()
                    .ok_or_else(sfx_review_service_unavailable)?
                    .list_batches()
                    .map_err(ToolFailure::from)?;
                Ok(json!(
                    batches
                        .into_iter()
                        .map(sfx_review_status_json)
                        .collect::<Vec<_>>()
                ))
            }
            "get_job" => {
                let arguments = decode_arguments::<JobArguments>(arguments)?;
                let state = self
                    .generation_service
                    .get_job(&arguments.job_id)
                    .map_err(ToolFailure::from)?;
                public_job_state_json(state)
            }
            "list_jobs" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                self.generation_service
                    .list_jobs()
                    .into_iter()
                    .map(public_job_state_json)
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::from)
            }
            "get_project_overview" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let overview = self.generation_service.get_project_overview();
                let recent_job = overview.recent_job.map(public_job_state_json).transpose()?;
                Ok(json!({
                    "projectId": overview.project_id,
                    "displayName": overview.display_name,
                    "revision": overview.revision,
                    "generatedAssets": overview.generated_assets,
                    "recentJob": recent_job,
                }))
            }
            "cancel_job" => {
                let arguments = decode_arguments::<JobArguments>(arguments)?;
                let state = self
                    .generation_service
                    .cancel_job(&arguments.job_id)
                    .map_err(ToolFailure::from)?;
                public_job_state_json(state)
            }
            "get_app_info" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let info = self.app_service.get_app_info().map_err(ToolFailure::from)?;
                Ok(json!({
                    "name": info.name(),
                    "version": info.version(),
                    "sampleRateHz": info.sample_rate_hz(),
                }))
            }
            "get_model_runtime_overview" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                serde_json::to_value(
                    self.model_runtime
                        .get_model_runtime_overview()
                        .map_err(ToolFailure::from)?,
                )
                .map_err(serialization_failure)
            }
            "get_capabilities" => {
                let _arguments = decode_arguments::<EmptyArguments>(arguments)?;
                let expert_prompt_writer_configured = match &self.ai_provider_service {
                    Some(service) => service
                        .list()
                        .map(|providers| !providers.is_empty())
                        .map_err(ToolFailure::from)?,
                    None => false,
                };
                let model_runtime = self
                    .model_runtime
                    .get_model_runtime_overview()
                    .map_err(ToolFailure::from)?;
                let music_route_overview = self.music_route_overview.get_music_route_overview();
                Ok(json!({
                    "apiVersion": ORCHESTRATION_API_VERSION,
                    "transport": "stdio",
                    "generation": {
                        "music": {
                            "apiVersion": "2.0",
                            "musicContractVersion": 2,
                            "styleProfiles": [
                                { "id": "rock-balanced-v1", "label": "Rock" },
                                { "id": "rnb-balanced-v1", "label": "R&B" },
                                { "id": "folk-balanced-v1", "label": "Folk" },
                                { "id": "rap-balanced-v1", "label": "Rap" },
                                { "id": "edm-balanced-v1", "label": "EDM" },
                                { "id": "mainstream-pop-balanced-v1", "label": "Mainstream Pop" },
                                { "id": "pop-ballad-balanced-v1", "label": "Pop Ballad" }
                            ],
                            "modePermissions": {
                                "simple": {
                                    "qualityPolicies": ["arrangement_guarded"],
                                    "renderScopes": ["full_song"],
                                    "densityProfiles": ["balanced-v1"],
                                    "advancedControls": false,
                                    "promptWriter": false
                                },
                                "advanced": {
                                    "qualityPolicies": ["arrangement_guarded"],
                                    "renderScopes": ["full_song"],
                                    "densityProfiles": ["balanced-v1"],
                                    "advancedControls": true,
                                    "promptWriter": false
                                },
                                "expert": {
                                    "qualityPolicies": ["candidate_only", "arrangement_guarded"],
                                    "renderScopesByQualityPolicy": {
                                        "candidate_only": ["full_song", "section", "layer"],
                                        "arrangement_guarded": ["full_song"]
                                    },
                                    "densityProfiles": ["balanced-v1", "intentional-minimal-v1"],
                                    "advancedControls": false,
                                    "promptWriter": true
                                }
                            },
                            "routeReadiness": music_route_overview_json(&music_route_overview),
                            "candidateOnly": true,
                            "finalAcceptance": "human-review-required",
                            "totalController": "not-implemented"
                        },
                        "soundEffects": {
                            "modelIndependentEntry": true,
                            "providerReadinessTool": "get_sfx_production_route_overview",
                            "reviewStatusTool": "list_sfx_review_batches",
                            "candidateOnly": true,
                            "humanReviewRequired": true,
                            "qualificationGranted": false
                        },
                        "singleGpuDispatcher": true,
                        "progress": "poll"
                    },
                    "orchestration": {
                        "requestIdempotency": true,
                        "workflowCorrelation": true,
                        "managedArtifactDelivery": !self.controller_root_ids.is_empty(),
                        "deliveryRootIds": self.controller_root_ids.clone(),
                        "relativeWavPathsOnly": true
                    },
                    "expertMode": {
                        "configured": expert_prompt_writer_configured,
                        "networkScope": "prompt-writer-text-only",
                        "remoteOutputFields": ["prompt", "lyrics"],
                        "audioGeneration": "local-only"
                    },
                    "modelRuntime": model_runtime
                }))
            }
            "get_waveform_peaks" => {
                let arguments = decode_arguments::<WaveformArguments>(arguments)?;
                let state = self
                    .generation_service
                    .get_job(&arguments.job_id)
                    .map_err(ToolFailure::from)?;
                require_public_waveform_job_kind(state.kind)?;
                if state.status != JobStatus::Succeeded {
                    return Err(ToolFailure::from(WaveformError::JobNotReady));
                }
                let result = state
                    .result
                    .ok_or_else(|| ToolFailure::from(WaveformError::ResultMissing))?;
                let peaks = self
                    .waveform_service
                    .get_peaks(&result.wav_path, arguments.buckets)
                    .map_err(ToolFailure::from)?;
                Ok(json!(peaks))
            }
            _ => Err(ToolFailure::generic(
                "MCP_TOOL_NOT_FOUND",
                format!("unknown Timbre tool: {name}"),
            )),
        }
    }
}

fn require_public_waveform_job_kind(kind: GenerationJobKind) -> Result<(), ToolFailure> {
    if kind == GenerationJobKind::Sfx {
        return Err(ToolFailure::generic(
            "SFX_REVIEW_TOKEN_REQUIRED",
            "SFX candidate waveforms are available only through the blind review package token",
        ));
    }
    Ok(())
}

fn music_entry_service_unavailable() -> ToolFailure {
    ToolFailure::generic(
        "MUSIC_ENTRY_SERVICE_UNAVAILABLE",
        "Batch 2 music entry services are unavailable in this MCP composition",
    )
}

fn sfx_production_service_unavailable() -> ToolFailure {
    ToolFailure::generic(
        "SFX_PRODUCTION_ENTRY_UNAVAILABLE",
        "the model-independent SFX production entry is unavailable in this MCP composition",
    )
}

fn sfx_review_service_unavailable() -> ToolFailure {
    ToolFailure::generic(
        "SFX_REVIEW_SERVICE_UNAVAILABLE",
        "the durable SFX review projection is unavailable in this MCP composition",
    )
}

fn sfx_production_receipt_json(result: timbre_application::SfxProductionBatchReceiptV1) -> Value {
    json!({
        "schemaVersion": result.schema_version,
        "requestId": result.request_id,
        "requestFingerprintSha256": result.request_fingerprint_sha256,
        "candidateCount": result.candidate_count,
        "candidates": result.candidates.into_iter().map(|candidate| json!({
            "candidateIndex": candidate.candidate_index,
            "jobId": candidate.job_id,
        })).collect::<Vec<_>>(),
        "idempotentReplay": result.idempotent_replay,
        "humanReviewRequired": result.human_review_required,
        "qualificationGranted": false,
    })
}

fn sfx_production_route_overview_json(
    result: timbre_application::SfxProductionRouteOverviewV1,
) -> Value {
    json!({
        "schemaVersion": result.schema_version,
        "availability": result.availability,
        "blockerCode": result.blocker_code,
        "categories": result.categories.into_iter().map(|route| json!({
            "category": route.category,
            "status": route.status,
            "qualificationReportId": route.qualification_report_id,
            "qualificationReportSha256": route.qualification_report_sha256,
            "qualificationGranted": false,
        })).collect::<Vec<_>>(),
        "humanReviewRequired": result.human_review_required,
        "qualificationGranted": false,
    })
}

fn sfx_review_status_json(result: timbre_application::SfxReviewBatchProjectionV1) -> Value {
    let summary = result.summary;
    let technical_pass_rate = fixed_denominator_pass_rate(
        summary.technical_pass_count,
        summary.expected_candidate_count,
    );
    let human_pass_rate =
        fixed_denominator_pass_rate(summary.human_pass_count, summary.expected_candidate_count);
    json!({
        "schemaVersion": result.schema_version,
        "requestId": result.request_id,
        "category": result.category,
        "summary": {
            "expectedCandidateCount": summary.expected_candidate_count,
            "observedCandidateCount": summary.observed_candidate_count,
            "runtimeFailureCount": summary.runtime_failure_count,
            "runtimeCancelledCount": summary.runtime_cancelled_count,
            "generatedCount": summary.generated_count,
            "technicalPassCount": summary.technical_pass_count,
            "technicalRejectionCount": summary.technical_rejection_count,
            "technicalPassRate": technical_pass_rate,
            "humanReviewedCount": summary.human_reviewed_count,
            "humanPassCount": summary.human_pass_count,
            "humanFailCount": summary.human_fail_count,
            "humanPassRate": human_pass_rate,
            "severeFailureCount": summary.severe_failure_count,
            "machineFalseReassuranceCount": summary.machine_false_reassurance_count,
            "duplicateCount": summary.duplicate_count,
            "awaitingHumanReviewCount": summary.awaiting_human_review_count,
            "status": summary.status,
            "qualificationGranted": false,
            "summarySha256": summary.summary_sha256,
        },
        "qualificationGranted": false,
    })
}

fn sfx_stage_a_preparation_json(preparation: SfxStageAPreparationV1) -> Value {
    json!({
        "schemaVersion": preparation.schema_version,
        "suiteId": preparation.suite_id,
        "suiteSha256": preparation.suite_sha256,
        "planId": preparation.plan_id,
        "planSha256": preparation.plan_sha256,
        "categories": preparation.categories.into_iter().map(|category| json!({
            "category": category.category,
            "scenarioIds": category.scenario_ids,
            "scenarioCount": category.scenario_count,
            "trialCount": category.trial_count,
        })).collect::<Vec<_>>(),
        "strategyCount": preparation.strategy_count,
        "seedCount": preparation.seed_count,
        "expectedTrialCount": preparation.expected_trial_count,
        "blockerCodes": preparation.blocker_codes,
        "realRunAuthorized": preparation.real_run_authorized,
        "qualificationGranted": preparation.qualification_granted,
    })
}

fn public_job_state_json(state: JobState) -> Result<Value, ToolFailure> {
    if state.kind == GenerationJobKind::Music {
        return serde_json::to_value(state).map_err(serialization_failure);
    }
    let artifact_available = state.result.is_some();
    let result = artifact_available.then(|| {
        json!({
            "candidateArtifactAvailable": true,
            "humanReviewRequired": true,
            "qualificationGranted": false,
        })
    });
    let error = state.error.map(|error| json!({ "code": error.code }));
    let stage = match state.status {
        JobStatus::Queued => "queued",
        JobStatus::Running => "running",
        JobStatus::Succeeded => "succeeded",
        JobStatus::Failed => "failed",
        JobStatus::Cancelled => "cancelled",
    };
    Ok(json!({
        "jobId": state.job_id,
        "context": null,
        "kind": "sfx",
        "status": state.status,
        "progress": state.progress,
        "stage": stage,
        "result": result,
        "error": error,
    }))
}

fn fixed_denominator_pass_rate(pass_count: u8, expected_candidate_count: u8) -> f64 {
    if expected_candidate_count == 0 {
        0.0
    } else {
        f64::from(pass_count) / f64::from(expected_candidate_count)
    }
}

fn music_submission_json(result: timbre_application::MusicGenerationSubmissionV2) -> Value {
    json!({
        "requestId": result.request_id,
        "candidateId": result.candidate_id,
        "jobReference": result.job_reference,
        "qualityStatus": result.quality_status,
        "idempotentReplay": result.idempotent_replay
    })
}

fn music_preview_json(preview: timbre_application::MusicArrangementPreviewV2) -> Value {
    json!({
        "compilerVersion": preview.compiler_version,
        "arrangementPlanSha256": preview.arrangement_plan_sha256,
        "profileId": preview.profile_id,
        "renderScope": preview.render_scope,
        "sections": preview.sections.into_iter().map(|section| json!({
            "sectionId": section.section_id,
            "sectionFunction": section.function,
            "startFrame": section.start_frame,
            "endFrame": section.end_frame,
            "roles": music_section_roles_json(section.roles)
        })).collect::<Vec<_>>()
    })
}

/// Converts the application-owned, snake_case overview to the MCP wire contract. The overview
/// is a pure read-only projection; unlike submission arguments it has no caller-selectable
/// route, component evidence, readiness bit, fingerprint, path, or authority.
fn music_route_overview_json(overview: &MusicRouteOverviewV1) -> Value {
    json!({
        "schemaVersion": overview.schema_version,
        "genericAceSingleMixSubstrate": music_route_overview_entry_json(
            &overview.generic_ace_single_mix_substrate,
        ),
        "publicExpertCandidateProfiles": overview
            .public_expert_candidate_profiles
            .iter()
            .map(music_route_overview_entry_json)
            .collect::<Vec<_>>(),
        "guardedFullSongRoutes": overview
            .guarded_full_song_routes
            .iter()
            .map(music_route_overview_entry_json)
            .collect::<Vec<_>>(),
        "sectionCandidateRoute": music_route_overview_entry_json(&overview.section_candidate_route),
        "layerCandidateRoute": music_route_overview_entry_json(&overview.layer_candidate_route),
    })
}

fn music_route_overview_entry_json(entry: &MusicRouteOverviewEntryV1) -> Value {
    json!({
        "visibility": entry.visibility,
        "routeId": entry.route_id.as_str(),
        "contractVersion": entry.contract_version,
        "resolverVersion": entry.resolver_version,
        "profileId": entry.profile_id,
        "productMode": entry.product_mode,
        "qualityPolicy": entry.quality_policy,
        "renderScope": entry.render_scope,
        "renderTarget": entry.render_target.as_ref().map(music_route_render_target_json),
        "densityProfileId": entry.density_profile_id,
        "vocalPerformance": music_route_vocal_performance_json(&entry.vocal_performance),
        "advancedControls": entry.advanced_controls.as_ref().map(music_route_advanced_controls_json),
        "lmThinking": entry.lm_thinking,
        "referenceScope": entry.reference_scope,
        "status": entry.status,
        "requiredComponents": entry.required_components,
        "optionalComponents": entry.optional_components,
        "supportedReferenceScopes": entry.supported_reference_scopes,
        "candidateOnly": entry.candidate_only,
        "guardedVerified": entry.guarded_verified,
        "componentEvidence": entry.component_evidence.iter().map(|evidence| json!({
            "component": evidence.component,
            "state": evidence.state,
        })).collect::<Vec<_>>(),
        "blockers": entry.blockers.iter().map(|blocker| json!({
            "code": blocker.code.as_str(),
            "guidance": blocker.guidance,
        })).collect::<Vec<_>>(),
        "limitations": entry.limitations.iter().map(|limitation| json!({
            "code": limitation.code.as_str(),
            "guidance": limitation.guidance,
        })).collect::<Vec<_>>(),
        "dependencyFingerprintSha256": entry.dependency_fingerprint_sha256,
    })
}

fn music_route_render_target_json(target: &RenderTarget) -> Value {
    json!({
        "sectionId": target.section_id,
        "role": target.role,
    })
}

fn music_route_vocal_performance_json(vocal: &VocalPerformance) -> Value {
    json!({
        "presence": vocal.presence,
        "delivery": vocal.delivery,
        "foregroundPriority": vocal.foreground_priority,
    })
}

fn music_route_advanced_controls_json(controls: &AdvancedControls) -> Value {
    json!({
        "steps": controls.steps,
        "guidanceMilli": controls.guidance_milli,
        "bpm": controls.bpm,
        "keySignature": controls.key_signature.as_ref().map(|key| json!({
            "tonic": key.tonic,
            "mode": key.mode,
        })),
        "timeSignature": {
            "numerator": controls.time_signature.numerator,
            "denominator": controls.time_signature.denominator,
        },
        "lmThinking": controls.lm_thinking,
    })
}

fn music_role_contract_json(role: timbre_application::RoleContract) -> Value {
    json!({
        "presence": role.presence,
        "activity": role.activity,
        "register": role.register,
        "foregroundRole": role.foreground_role,
        "entryMethod": role.entry_method,
        "exitMethod": role.exit_method
    })
}

fn music_section_roles_json(roles: timbre_application::SectionRoles) -> Value {
    json!({
        "rhythm": music_role_contract_json(roles.rhythm),
        "bass": music_role_contract_json(roles.bass),
        "harmony": music_role_contract_json(roles.harmony),
        "motifCountermelody": music_role_contract_json(roles.motif_countermelody),
        "textureSpace": music_role_contract_json(roles.texture_space),
        "transitionFill": music_role_contract_json(roles.transition_fill)
    })
}

fn music_candidate_json(
    candidate: timbre_application::MusicArrangementCandidateProjectionV2,
) -> Value {
    json!({
        "requestId": candidate.request_id,
        "candidateId": candidate.candidate_id,
        "productMode": candidate.product_mode,
        "styleProfileId": candidate.style_profile_id,
        "qualityPolicy": candidate.quality_policy,
        "renderScope": candidate.render_scope,
        "densityProfileId": candidate.density_profile_id,
        "qualityStatus": candidate.quality_status,
        "dispatchStatus": candidate.dispatch_status,
        "jobReference": candidate.job_reference,
        "arrangementPlanSha256": candidate.arrangement_plan_sha256
    })
}

fn initialize_result(params: &Value) -> Value {
    let protocol_version = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_PROTOCOL_VERSION);
    json!({
        "protocolVersion": protocol_version,
        "capabilities": { "tools": {} },
        "serverInfo": {
            "name": SERVER_NAME,
            "version": env!("CARGO_PKG_VERSION"),
        }
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "preview_music_arrangement_v2",
            "description": "Compile a local-only safe arrangement preview; it neither admits a ModelPack nor creates a candidate.",
            "inputSchema": music_request_v2_schema(),
            "outputSchema": music_preview_output_schema()
        },
        {
            "name": "submit_music_v2",
            "description": "Submit a v2 music request through the authoritative Batch 1 durable candidate flow.",
            "inputSchema": music_submission_v2_schema(false),
            "outputSchema": music_submission_output_schema()
        },
        {
            "name": "submit_expert_music_v2",
            "description": "Use Prompt Writer only after local admission, then submit its prompt/lyrics through the same durable v2 candidate flow.",
            "inputSchema": music_submission_v2_schema(true),
            "outputSchema": music_submission_output_schema()
        },
        {
            "name": "list_music_candidates_v2",
            "description": "List persisted music candidates; no listed or rendered candidate is final project acceptance.",
            "inputSchema": empty_input_schema(),
            "outputSchema": { "type": "array", "items": music_candidate_output_schema() }
        },
        {
            "name": "submit_sfx_production",
            "description": "Submit a provider-neutral sound-design request for bounded candidate generation. Every candidate remains human-review-required and unqualified.",
            "inputSchema": sfx_production_request_schema(),
            "outputSchema": sfx_production_receipt_schema()
        },
        {
            "name": "get_sfx_production_route_overview",
            "description": "Return backend-owned provider availability and all seven category route states without private model paths or runtime controls.",
            "inputSchema": empty_input_schema(),
            "outputSchema": sfx_production_route_overview_schema()
        },
        {
            "name": "get_sfx_stage_a_preparation",
            "description": "Return the immutable offline Stage A diagnostic matrix summary. This read-only tool cannot start a model run, expose frozen seeds, or grant qualification.",
            "inputSchema": empty_input_schema(),
            "outputSchema": sfx_stage_a_preparation_schema()
        },
        {
            "name": "list_sfx_review_batches",
            "description": "List durable SFX candidate denominators and technical/human review counts. No batch in this projection is qualification or release approval.",
            "inputSchema": empty_input_schema(),
            "outputSchema": { "type": "array", "items": sfx_review_status_schema() }
        },
        {
            "name": "get_job",
            "description": "Return the current state of a generation job.",
            "inputSchema": job_input_schema(),
            "outputSchema": job_state_output_schema()
        },
        {
            "name": "list_jobs",
            "description": "List generation jobs persisted in the project document.",
            "inputSchema": empty_input_schema(),
            "outputSchema": { "type": "array", "items": job_state_output_schema() }
        },
        {
            "name": "get_project_overview",
            "description": "Return the project document summary and generated asset projection.",
            "inputSchema": empty_input_schema(),
            "outputSchema": project_overview_output_schema()
        },
        {
            "name": "cancel_job",
            "description": "Cancel a queued or running generation job.",
            "inputSchema": job_input_schema(),
            "outputSchema": job_state_output_schema()
        },
        {
            "name": "get_app_info",
            "description": "Return canonical Timbre application information.",
            "inputSchema": empty_input_schema(),
            "outputSchema": {
                "type": "object",
                "required": ["name", "version", "sampleRateHz"],
                "properties": {
                    "name": { "type": "string" },
                    "version": { "type": "string" },
                    "sampleRateHz": { "type": "integer" }
                }
            }
        },
        {
            "name": "get_model_runtime_overview",
            "description": "Return the read-only local ModelPack inventory and generation readiness.",
            "inputSchema": empty_input_schema(),
            "outputSchema": model_runtime_overview_schema()
        },
        {
            "name": "get_capabilities",
            "description": "Return Timbre external-orchestration, delivery, preset, and network-boundary capabilities.",
            "inputSchema": empty_input_schema(),
            "outputSchema": {
                "type": "object",
                "required": ["apiVersion", "transport", "generation", "orchestration", "expertMode", "modelRuntime"],
                "properties": {
                    "apiVersion": { "type": "string" },
                    "transport": { "type": "string" },
                    "generation": { "type": "object" },
                    "orchestration": { "type": "object" },
                    "expertMode": { "type": "object" },
                    "modelRuntime": model_runtime_overview_schema()
                }
            }
        },
        {
            "name": "get_waveform_peaks",
            "description": "Read normalized waveform peaks for a completed generation job.",
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["jobId", "buckets"],
                "properties": {
                    "jobId": { "type": "string" },
                    "buckets": { "type": "integer", "minimum": 16, "maximum": 8192 }
                }
            },
            "outputSchema": { "type": "array", "items": { "type": "number" } }
        }
    ])
}

fn music_request_v2_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "schemaVersion", "requestId", "projectId", "productMode", "styleProfileId",
            "qualityPolicy", "renderScope", "renderTarget", "densityProfileId",
            "intentionalMinimalReason", "vocalPerformance", "advancedControls",
            "arrangementContractVersion", "durationFrames", "description", "lyrics",
            "referenceUse", "parentCandidateSha256"
        ],
        "properties": {
            "schemaVersion": { "const": "2.0.0" },
            "requestId": { "type": "string", "pattern": "^music-request-v2-[a-f0-9]{16}$" },
            "projectId": { "type": "string", "pattern": "^[0-9a-fA-F-]{36}$" },
            "productMode": { "enum": ["simple", "advanced", "expert"] },
            "styleProfileId": { "enum": ["rock-balanced-v1", "rnb-balanced-v1", "folk-balanced-v1", "rap-balanced-v1", "edm-balanced-v1", "mainstream-pop-balanced-v1", "pop-ballad-balanced-v1"] },
            "qualityPolicy": { "enum": ["arrangement_guarded", "candidate_only"] },
            "renderScope": { "enum": ["full_song", "section", "layer"] },
            "renderTarget": {
                "type": ["object", "null"],
                "additionalProperties": false,
                "required": ["sectionId", "role"],
                "properties": {
                    "sectionId": { "type": "string", "pattern": "^[a-z][a-z0-9_-]{1,63}$" },
                    "role": { "type": ["string", "null"], "enum": [null, "rhythm", "bass", "harmony", "motif_countermelody", "texture_space", "transition_fill"] }
                }
            },
            "densityProfileId": { "enum": ["balanced-v1", "intentional-minimal-v1"] },
            "intentionalMinimalReason": { "type": ["string", "null"], "maxLength": 500 },
            "vocalPerformance": {
                "type": "object", "additionalProperties": false,
                "required": ["presence", "delivery", "foregroundPriority"],
                "properties": {
                    "presence": { "enum": ["instrumental", "lead_vocal", "lead_duet"] },
                    "delivery": { "type": ["string", "null"], "enum": [null, "restrained", "intimate", "breathy", "clear", "powerful", "belting"] },
                    "foregroundPriority": { "enum": ["none", "low", "medium", "high"] }
                }
            },
            "advancedControls": {
                "type": ["object", "null"],
                "additionalProperties": false,
                "required": ["steps", "guidanceMilli", "bpm", "keySignature", "timeSignature", "lmThinking"],
                "properties": {
                    "steps": { "type": "integer", "minimum": 1, "maximum": 200 },
                    "guidanceMilli": { "type": "integer", "minimum": 0, "maximum": 30000 },
                    "bpm": { "type": ["integer", "null"], "minimum": 30, "maximum": 300 },
                    "keySignature": {
                        "type": ["object", "null"], "additionalProperties": false,
                        "required": ["tonic", "mode"],
                        "properties": {
                            "tonic": { "enum": ["C", "C#", "Db", "D", "D#", "Eb", "E", "F", "F#", "Gb", "G", "G#", "Ab", "A", "A#", "Bb", "B"] },
                            "mode": { "enum": ["major", "minor"] }
                        }
                    },
                    "timeSignature": { "type": "object", "additionalProperties": false, "required": ["numerator", "denominator"], "properties": { "numerator": { "type": "integer", "minimum": 1, "maximum": 16 }, "denominator": { "enum": [2, 4, 8, 16] } } },
                    "lmThinking": { "type": "boolean" }
                }
            },
            "arrangementContractVersion": { "const": "1.0.0" },
            "durationFrames": { "type": "integer", "minimum": 1, "maximum": 9_007_199_254_740_991_u64 },
            "description": { "type": "string", "minLength": 1, "maxLength": 2000 },
            "lyrics": { "type": ["string", "null"], "maxLength": 12000 },
            "referenceUse": { "type": "object", "additionalProperties": false, "required": ["assetId", "scope"], "properties": { "assetId": { "type": ["string", "null"], "pattern": "^[0-9a-fA-F-]{36}$" }, "scope": { "enum": ["none", "timbre_only", "vocal_character", "groove", "arrangement", "full_acoustic"] } } },
            "parentCandidateSha256": { "type": ["string", "null"], "pattern": "^[a-f0-9]{64}$" }
        }
    })
}

fn music_submission_v2_schema(expert: bool) -> Value {
    let mut properties = serde_json::Map::from_iter([
        ("request".to_owned(), music_request_v2_schema()),
        ("context".to_owned(), music_orchestration_context_schema()),
    ]);
    if expert {
        properties.insert(
            "providerId".to_owned(),
            json!({ "type": ["string", "null"] }),
        );
    }
    Value::Object(serde_json::Map::from_iter([
        ("type".to_owned(), json!("object")),
        ("additionalProperties".to_owned(), json!(false)),
        ("required".to_owned(), json!(["request"])),
        ("properties".to_owned(), Value::Object(properties)),
    ]))
}

fn music_orchestration_context_schema() -> Value {
    json!({
        "type": ["object", "null"],
        "additionalProperties": false,
        "required": ["workflowId", "delivery"],
        "properties": {
            "workflowId": { "type": ["string", "null"], "maxLength": 128, "pattern": "^[A-Za-z0-9._-]+$" },
            "delivery": {
                "type": ["object", "null"], "additionalProperties": false,
                "required": ["rootId", "relativePath", "conflictPolicy"],
                "properties": {
                    "rootId": { "type": "string", "minLength": 1, "maxLength": 64 },
                    "relativePath": { "type": "string", "minLength": 5, "maxLength": 512 },
                    "conflictPolicy": { "enum": ["fail", "replace"] }
                }
            }
        }
    })
}

fn music_submission_output_schema() -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["requestId", "candidateId", "jobReference", "qualityStatus", "idempotentReplay"],
        "properties": {
            "requestId": { "type": "string" }, "candidateId": { "type": "string" },
            "jobReference": { "type": "string" }, "qualityStatus": { "const": "planned" },
            "idempotentReplay": { "type": "boolean" }
        }
    })
}

fn music_preview_output_schema() -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["compilerVersion", "arrangementPlanSha256", "profileId", "renderScope", "sections"],
        "properties": {
            "compilerVersion": { "type": "string" }, "arrangementPlanSha256": { "type": "string" },
            "profileId": { "enum": ["rock-balanced-v1", "rnb-balanced-v1", "folk-balanced-v1", "rap-balanced-v1", "edm-balanced-v1", "mainstream-pop-balanced-v1", "pop-ballad-balanced-v1"] },
            "renderScope": { "enum": ["full_song", "section", "layer"] },
            "sections": {
                "type": "array",
                "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["sectionId", "sectionFunction", "startFrame", "endFrame", "roles"],
                    "properties": {
                        "sectionId": { "type": "string" }, "sectionFunction": { "type": "string" },
                        "startFrame": { "type": "integer", "minimum": 0 }, "endFrame": { "type": "integer", "minimum": 1 },
                        "roles": music_section_roles_output_schema()
                    }
                }
            }
        }
    })
}

fn music_section_roles_output_schema() -> Value {
    let role = json!({
        "type": "object", "additionalProperties": false,
        "required": ["presence", "activity", "register", "foregroundRole", "entryMethod", "exitMethod"],
        "properties": {
            "presence": { "type": "string" }, "activity": { "type": "string" },
            "register": { "type": "string" }, "foregroundRole": { "type": "string" },
            "entryMethod": { "type": "string" }, "exitMethod": { "type": "string" }
        }
    });
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["rhythm", "bass", "harmony", "motifCountermelody", "textureSpace", "transitionFill"],
        "properties": {
            "rhythm": role.clone(), "bass": role.clone(), "harmony": role.clone(),
            "motifCountermelody": role.clone(), "textureSpace": role.clone(), "transitionFill": role
        }
    })
}

fn music_candidate_output_schema() -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["requestId", "candidateId", "productMode", "styleProfileId", "qualityPolicy", "renderScope", "densityProfileId", "qualityStatus", "dispatchStatus", "jobReference", "arrangementPlanSha256"],
        "properties": {
            "requestId": { "type": "string" }, "candidateId": { "type": "string" },
            "productMode": { "type": "string" }, "styleProfileId": { "type": "string" },
            "qualityPolicy": { "type": "string" }, "renderScope": { "type": "string" },
            "densityProfileId": { "type": "string" }, "qualityStatus": { "type": "string" },
            "dispatchStatus": { "type": "string" }, "jobReference": { "type": ["string", "null"] },
            "arrangementPlanSha256": { "type": "string" }
        }
    })
}

fn sfx_production_request_schema() -> Value {
    let text = json!({
        "type": "string", "minLength": 1, "maxLength": 240,
        "pattern": "^(?!\\s*$)(?!\\s*(?:/|\\\\|[A-Za-z]:[/\\\\]))(?!.*(?:[Hh][Tt][Tt][Pp][Ss]?://|\\.\\.[/\\\\]))[^\\u0000-\\u001f\\u007f-\\u009f;&|`$<>]+$"
    });
    let materials = json!({ "type": "array", "minItems": 1, "maxItems": 8, "uniqueItems": true, "items": text.clone() });
    let desired_timbre = json!({ "type": "array", "minItems": 1, "maxItems": 12, "uniqueItems": true, "items": text.clone() });
    let recognition_cues = json!({ "type": "array", "minItems": 1, "maxItems": 8, "uniqueItems": true, "items": text.clone() });
    let forbidden_artifacts = json!({ "type": "array", "minItems": 1, "maxItems": 16, "uniqueItems": true, "items": text.clone() });
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["schemaVersion", "requestId", "workflowId", "candidateCount", "intent"],
        "properties": {
            "schemaVersion": { "const": "1.0.0" },
            "requestId": { "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,127}$" },
            "workflowId": { "anyOf": [{ "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,127}$" }, { "type": "null" }] },
            "candidateCount": { "type": "integer", "minimum": 2, "maximum": 8 },
            "intent": {
                "type": "object", "additionalProperties": false,
                "required": ["schemaVersion", "intentId", "eventKey", "locale", "category", "useCase", "design", "constraints", "layerRoles", "masteringProfile", "humanReviewRequired"],
                "properties": {
                    "schemaVersion": { "const": "1.0.0" },
                    "intentId": { "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,127}$" },
                    "eventKey": { "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,127}$" },
                    "locale": { "enum": ["zh-CN", "en-US"] },
                    "category": { "enum": ["ui", "action", "skill", "weapon", "impact", "foley", "ambience"] },
                    "useCase": { "enum": ["one_shot", "sequence", "loop", "isolated_layer"] },
                    "design": {
                        "type": "object", "additionalProperties": false,
                        "required": ["source", "action", "object", "materials", "energyCharacter", "temporal", "perspective", "space", "desiredTimbre", "recognitionCues"],
                        "properties": {
                            "source": text.clone(), "action": text.clone(), "object": text.clone(), "materials": materials,
                            "energyCharacter": { "anyOf": [text.clone(), { "type": "null" }] },
                            "temporal": {
                                "type": "object", "additionalProperties": false,
                                "required": ["onset", "body", "tail", "targetMs", "loop"],
                                "properties": { "onset": text.clone(), "body": text.clone(), "tail": text.clone(), "targetMs": { "type": "integer", "minimum": 50, "maximum": 120000 }, "loop": { "type": "boolean" } }
                            },
                            "perspective": text.clone(), "space": text.clone(), "desiredTimbre": desired_timbre, "recognitionCues": recognition_cues
                        }
                    },
                    "constraints": {
                        "type": "object", "additionalProperties": false,
                        "required": ["forbiddenArtifacts", "speech", "music"],
                        "properties": { "forbiddenArtifacts": forbidden_artifacts, "speech": { "enum": ["forbidden", "nonverbal_only", "allowed"] }, "music": { "enum": ["forbidden", "allowed"] } }
                    },
                    "layerRoles": { "type": "array", "minItems": 1, "maxItems": 8, "uniqueItems": true, "items": { "enum": ["transient", "body", "detail", "tail", "bed", "motion", "mechanism", "debris"] } },
                    "masteringProfile": { "enum": ["general_transparent", "ui_tonal_soft", "magic_energy", "projectile_whoosh", "impact_heavy", "material_bright", "ambience_natural", "foley_natural", "low_frequency_cinematic"] },
                    "humanReviewRequired": { "const": true }
                },
                "allOf": [
                    {
                        "if": { "properties": { "useCase": { "const": "loop" } }, "required": ["useCase"] },
                        "then": { "properties": { "design": { "properties": { "temporal": { "properties": { "loop": { "const": true } } } } } } },
                        "else": { "properties": { "design": { "properties": { "temporal": { "properties": { "loop": { "const": false } } } } } } }
                    },
                    {
                        "if": { "properties": { "useCase": { "const": "isolated_layer" } }, "required": ["useCase"] },
                        "then": { "properties": { "layerRoles": { "minItems": 1, "maxItems": 1 } } }
                    },
                    {
                        "if": { "properties": { "category": { "const": "ambience" } }, "required": ["category"] },
                        "then": { "properties": { "useCase": { "enum": ["one_shot", "loop"] } } }
                    }
                ]
            }
        }
    })
}

fn sfx_production_receipt_schema() -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["schemaVersion", "requestId", "requestFingerprintSha256", "candidateCount", "candidates", "idempotentReplay", "humanReviewRequired", "qualificationGranted"],
        "properties": {
            "schemaVersion": { "const": "1.0.0" }, "requestId": { "type": "string" }, "requestFingerprintSha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" },
            "candidateCount": { "type": "integer", "minimum": 2, "maximum": 8 },
            "candidates": { "type": "array", "minItems": 2, "maxItems": 8, "items": { "type": "object", "additionalProperties": false, "required": ["candidateIndex", "jobId"], "properties": { "candidateIndex": { "type": "integer", "minimum": 1, "maximum": 8 }, "jobId": { "type": "string" } } } },
            "idempotentReplay": { "type": "boolean" }, "humanReviewRequired": { "const": true }, "qualificationGranted": { "const": false }
        }
    })
}

fn sfx_production_route_overview_schema() -> Value {
    let categories = [
        "ui", "action", "skill", "weapon", "impact", "foley", "ambience",
    ]
    .into_iter()
    .map(sfx_production_category_readiness_schema)
    .collect::<Vec<_>>();
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["schemaVersion", "availability", "blockerCode", "categories", "humanReviewRequired", "qualificationGranted"],
        "properties": {
            "schemaVersion": { "const": "1.0.0" },
            "availability": { "enum": ["unavailable", "available_unapproved", "available"] },
            "blockerCode": { "anyOf": [{ "type": "string", "pattern": "^SFX_PROVIDER_[A-Z0-9_]+$", "maxLength": 96 }, { "type": "null" }] },
            "categories": { "type": "array", "minItems": 7, "maxItems": 7, "prefixItems": categories, "items": false },
            "humanReviewRequired": { "const": true }, "qualificationGranted": { "const": false }
        },
        "allOf": [{
            "if": { "properties": { "availability": { "const": "available" } }, "required": ["availability"] },
            "then": { "properties": { "blockerCode": { "type": "null" } } },
            "else": { "properties": { "blockerCode": { "type": "string", "pattern": "^SFX_PROVIDER_[A-Z0-9_]+$", "maxLength": 96 } } }
        }]
    })
}

fn sfx_production_category_readiness_schema(category: &str) -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["category", "status", "qualificationReportId", "qualificationReportSha256", "qualificationGranted"],
        "properties": {
            "category": { "const": category },
            "status": { "enum": ["unqualified", "diagnostic_only", "source_development_qualified"] },
            "qualificationReportId": { "anyOf": [{ "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,127}$" }, { "type": "null" }] },
            "qualificationReportSha256": { "anyOf": [{ "type": "string", "pattern": "^[0-9a-f]{64}$" }, { "type": "null" }] },
            "qualificationGranted": { "const": false }
        },
        "allOf": [{
            "if": { "properties": { "status": { "const": "source_development_qualified" } }, "required": ["status"] },
            "then": { "properties": { "qualificationReportId": { "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,127}$" }, "qualificationReportSha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" } } },
            "else": { "properties": { "qualificationReportId": { "type": "null" }, "qualificationReportSha256": { "type": "null" } } }
        }]
    })
}

fn sfx_review_status_schema() -> Value {
    let count = json!({ "type": "integer", "minimum": 0, "maximum": 8 });
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["schemaVersion", "requestId", "category", "summary", "qualificationGranted"],
        "properties": {
            "schemaVersion": { "const": "1.0.0" }, "requestId": { "type": "string" }, "category": { "enum": ["ui", "action", "skill", "weapon", "impact", "foley", "ambience"] },
            "summary": {
                "type": "object", "additionalProperties": false,
                "required": ["expectedCandidateCount", "observedCandidateCount", "runtimeFailureCount", "runtimeCancelledCount", "generatedCount", "technicalPassCount", "technicalRejectionCount", "technicalPassRate", "humanReviewedCount", "humanPassCount", "humanFailCount", "humanPassRate", "severeFailureCount", "machineFalseReassuranceCount", "duplicateCount", "awaitingHumanReviewCount", "status", "qualificationGranted", "summarySha256"],
                "properties": {
                    "expectedCandidateCount": { "type": "integer", "minimum": 2, "maximum": 8 }, "observedCandidateCount": count.clone(),
                    "runtimeFailureCount": count.clone(), "runtimeCancelledCount": count.clone(), "generatedCount": count.clone(), "technicalPassCount": count.clone(), "technicalRejectionCount": count.clone(), "humanReviewedCount": count.clone(), "humanPassCount": count.clone(), "humanFailCount": count.clone(), "severeFailureCount": count.clone(), "machineFalseReassuranceCount": count.clone(), "duplicateCount": count.clone(), "awaitingHumanReviewCount": count,
                    "technicalPassRate": { "type": "number", "minimum": 0, "maximum": 1 }, "humanPassRate": { "type": "number", "minimum": 0, "maximum": 1 },
                    "status": { "enum": ["incomplete", "awaiting_human_review", "review_complete_with_failures", "review_complete"] }, "qualificationGranted": { "const": false }, "summarySha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" }
                }
            },
            "qualificationGranted": { "const": false }
        }
    })
}

fn sfx_stage_a_preparation_schema() -> Value {
    let category = |name: &str, scenario_one: &str, scenario_two: &str| {
        json!({
            "type": "object", "additionalProperties": false,
            "required": ["category", "scenarioIds", "scenarioCount", "trialCount"],
            "properties": {
                "category": { "const": name },
                "scenarioIds": { "type": "array", "minItems": 2, "maxItems": 2, "uniqueItems": true, "prefixItems": [{ "const": scenario_one }, { "const": scenario_two }], "items": false },
                "scenarioCount": { "const": 2 },
                "trialCount": { "const": 12 }
            }
        })
    };
    let categories = [
        ("ui", "ui-confirm-rising-pair", "ui-error-soft-double"),
        (
            "impact",
            "impact-wooden-crate-drop",
            "impact-stone-block-hit",
        ),
        (
            "foley",
            "foley-leather-boot-step",
            "foley-cloth-jacket-turn",
        ),
        (
            "ambience",
            "ambience-forest-light-wind",
            "ambience-machine-room-steady",
        ),
    ]
    .into_iter()
    .map(|(name, scenario_one, scenario_two)| category(name, scenario_one, scenario_two))
    .collect::<Vec<_>>();
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["schemaVersion", "suiteId", "suiteSha256", "planId", "planSha256", "categories", "strategyCount", "seedCount", "expectedTrialCount", "blockerCodes", "realRunAuthorized", "qualificationGranted"],
        "properties": {
            "schemaVersion": { "const": "1.0.0" },
            "suiteId": { "const": "sfx-stage-a-core-v1" },
            "suiteSha256": { "const": "ab70800fd7dbaffc57599f80e742c0d8fe6ce6d2f12001ded2cbb16babbdd321" },
            "planId": { "const": "sfx-stage-a-core-plan-v1" },
            "planSha256": { "const": "8bf337debed8548dff8915755713274cea8193c2ac3c95c291b4b51c80024efb" },
            "categories": { "type": "array", "minItems": 4, "maxItems": 4, "prefixItems": categories, "items": false },
            "strategyCount": { "const": 2 },
            "seedCount": { "const": 3 },
            "expectedTrialCount": { "const": 48 },
            "blockerCodes": {
                "type": "array", "minItems": 2, "maxItems": 2,
                "prefixItems": [{ "const": "SFX_STAGE_A_REAL_RUN_NOT_AUTHORIZED" }, { "const": "SFX_STAGE_A_HUMAN_REVIEW_PENDING" }], "items": false
            },
            "realRunAuthorized": { "const": false },
            "qualificationGranted": { "const": false }
        }
    })
}

fn job_state_output_schema() -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["jobId", "kind", "status", "progress", "stage", "result", "error"],
        "properties": {
            "jobId": { "type": "string" },
            "context": { "type": ["object", "null"] },
            "kind": { "type": "string", "enum": ["music", "sfx"] },
            "status": { "type": "string", "enum": ["queued", "running", "succeeded", "failed", "cancelled"] },
            "progress": { "type": "number", "minimum": 0.0, "maximum": 1.0 },
            "stage": { "type": "string" },
            "result": { "type": ["object", "null"] },
            "error": { "type": ["object", "null"] }
        },
        "allOf": [{
            "if": { "properties": { "kind": { "const": "sfx" } }, "required": ["kind"] },
            "then": { "properties": {
                "context": { "type": "null" },
                "stage": { "enum": ["queued", "running", "succeeded", "failed", "cancelled"] },
                "result": { "anyOf": [
                    { "type": "null" },
                    { "type": "object", "additionalProperties": false, "required": ["candidateArtifactAvailable", "humanReviewRequired", "qualificationGranted"], "properties": { "candidateArtifactAvailable": { "const": true }, "humanReviewRequired": { "const": true }, "qualificationGranted": { "const": false } } }
                ] },
                "error": { "anyOf": [
                    { "type": "null" },
                    { "type": "object", "additionalProperties": false, "required": ["code"], "properties": { "code": { "type": "string" } } }
                ] }
            } }
        }]
    })
}

fn project_overview_output_schema() -> Value {
    json!({
        "type": "object", "additionalProperties": false,
        "required": ["projectId", "displayName", "revision", "generatedAssets", "recentJob"],
        "properties": {
            "projectId": { "type": "string" },
            "displayName": { "type": "string" },
            "revision": { "type": "integer", "minimum": 0 },
            "generatedAssets": {
                "type": "array",
                "items": { "type": "object", "additionalProperties": false, "required": ["assetId"], "properties": { "assetId": { "type": "string" } } }
            },
            "recentJob": { "anyOf": [{ "type": "null" }, job_state_output_schema()] }
        }
    })
}

fn job_input_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["jobId"],
        "properties": { "jobId": { "type": "string" } }
    })
}

fn empty_input_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {}
    })
}

fn model_runtime_overview_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["mode", "modelPackDirectory", "musicReady", "soundEffectsReady", "packs"],
        "properties": {
            "mode": { "type": "string", "enum": ["sourceDevelopment", "portable"] },
            "modelPackDirectory": { "type": "string" },
            "musicReady": { "type": "boolean" },
            "soundEffectsReady": { "type": "boolean" },
            "packs": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["packId", "displayName", "capability", "status", "version", "expectedDirectory", "detail"],
                    "properties": {
                        "packId": { "type": "string" },
                        "displayName": { "type": "string" },
                        "capability": { "type": "string", "enum": ["music", "soundEffects"] },
                        "status": { "type": "string", "enum": ["installed", "missing", "invalid", "incompatible"] },
                        "version": { "type": ["string", "null"] },
                        "expectedDirectory": { "type": "string" },
                        "detail": { "type": ["string", "null"] }
                    }
                }
            }
        }
    })
}

fn decode_arguments<T: DeserializeOwned>(arguments: Value) -> Result<T, ToolFailure> {
    serde_json::from_value(arguments)
        .map_err(|error| ToolFailure::generic("MCP_INVALID_ARGUMENTS", error.to_string()))
}

fn serialization_failure(error: serde_json::Error) -> ToolFailure {
    ToolFailure::generic("MCP_SERIALIZATION_ERROR", error.to_string())
}

fn tool_success(value: Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": value.to_string() }],
        "structuredContent": value,
        "isError": false
    })
}

fn tool_error(error: ToolFailure) -> Value {
    let ToolFailure {
        code,
        message,
        model_runtime,
        profile_id,
        route,
        quality_policy,
        render_scope,
        guidance,
    } = error;
    let mut value = json!({ "code": code, "message": message });
    if let Some(error) = model_runtime {
        value["packId"] = json!(error.pack_id);
        value["capability"] = json!(error.capability);
        value["guidance"] = json!(error.guidance);
    }
    if let Some(profile_id) = profile_id {
        value["profileId"] = json!(profile_id);
    }
    if let Some(route) = route {
        value["route"] = json!(route);
    }
    if let Some(quality_policy) = quality_policy {
        value["qualityPolicy"] = json!(quality_policy);
    }
    if let Some(render_scope) = render_scope {
        value["renderScope"] = json!(render_scope);
    }
    if let Some(guidance) = guidance {
        value["guidance"] = json!(guidance);
    }
    json!({
        "content": [{ "type": "text", "text": value.to_string() }],
        "structuredContent": value,
        "isError": true
    })
}

fn json_rpc_error(id: Value, code: i64, message: &'static str, data: Option<Value>) -> Value {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

impl From<AppInfoError> for ToolFailure {
    fn from(error: AppInfoError) -> Self {
        Self::generic(error.stable_code(), error.to_string())
    }
}

impl From<GenerationError> for ToolFailure {
    fn from(error: GenerationError) -> Self {
        match error {
            GenerationError::ModelRuntime(error) => Self::from(error),
            error => Self::generic(error.stable_code(), error.to_string()),
        }
    }
}

impl From<ModelRuntimeError> for ToolFailure {
    fn from(error: ModelRuntimeError) -> Self {
        Self {
            code: error.stable_code().to_owned(),
            message: error.to_string(),
            model_runtime: Some(error),
            profile_id: None,
            route: None,
            quality_policy: None,
            render_scope: None,
            guidance: None,
        }
    }
}

impl From<AiProviderError> for ToolFailure {
    fn from(error: AiProviderError) -> Self {
        Self::generic(error.stable_code(), error.to_string())
    }
}

impl From<ExpertGenerationError> for ToolFailure {
    fn from(error: ExpertGenerationError) -> Self {
        Self::generic(error.stable_code(), error.to_string())
    }
}

impl From<MusicArrangementError> for ToolFailure {
    fn from(error: MusicArrangementError) -> Self {
        Self {
            code: error.stable_code().to_owned(),
            message: error.to_string(),
            model_runtime: None,
            profile_id: error.metadata.profile_id,
            route: error.metadata.route,
            quality_policy: error.metadata.quality_policy,
            render_scope: error.metadata.render_scope,
            guidance: Some(error.metadata.guidance),
        }
    }
}

impl From<MusicGenerationEntryError> for ToolFailure {
    fn from(error: MusicGenerationEntryError) -> Self {
        if let Some(model_runtime) = error.model_runtime_error() {
            return Self::from(model_runtime.clone());
        }
        if let Some(arrangement) = error.arrangement_error() {
            return Self::from(arrangement.clone());
        }
        Self::generic(error.stable_code(), error.to_string())
    }
}

impl From<WaveformError> for ToolFailure {
    fn from(error: WaveformError) -> Self {
        Self::generic(error.stable_code(), error.to_string())
    }
}

impl From<SfxProductionEntryError> for ToolFailure {
    fn from(value: SfxProductionEntryError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<SfxProviderPlanningFailure> for ToolFailure {
    fn from(value: SfxProviderPlanningFailure) -> Self {
        Self::generic(value.code, value.message)
    }
}

impl From<SfxCandidateReviewError> for ToolFailure {
    fn from(value: SfxCandidateReviewError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        io::ErrorKind,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use serde_json::{Value, json};
    use timbre_application::{
        AdvancedControls, ArrangementRole, GenerationError, GenerationJobKind, JobError, JobId,
        JobResult, JobState, JobStatus, KeyMode, KeySignature, ModelRuntimeCapability,
        ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode, MusicGenerationEntryError,
        RenderTarget, TimeSignature, Tonic, VocalDelivery, VocalForegroundPriority,
        VocalPerformance, VocalPresence,
    };
    use timbre_infrastructure::runtime::RuntimePaths;

    use super::{
        McpMusicGenerationRequestV2, McpServer, McpSfxProductionRequestV1, ToolFailure,
        decode_arguments, fixed_denominator_pass_rate, music_route_advanced_controls_json,
        music_route_render_target_json, music_route_vocal_performance_json, public_job_state_json,
        require_public_waveform_job_kind, sfx_production_request_schema,
        sfx_stage_a_preparation_json, sfx_stage_a_preparation_schema, tool_definitions, tool_error,
    };

    static STARTUP_TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn sfx_public_rates_keep_failures_and_unreviewed_candidates_in_the_denominator() {
        assert_eq!(fixed_denominator_pass_rate(1, 8), 0.125);
        assert_eq!(fixed_denominator_pass_rate(0, 8), 0.0);
        assert_eq!(fixed_denominator_pass_rate(0, 0), 0.0);
    }

    #[test]
    fn stage_a_preparation_tool_is_read_only_strict_and_seed_free() {
        let service = timbre_application::SfxQualificationPreparationService::from_embedded_suite()
            .expect("Stage A preparation");
        let output = sfx_stage_a_preparation_json(service.public_preparation().clone());
        assert_eq!(output["expectedTrialCount"], 48);
        assert_eq!(
            output["categories"].as_array().expect("categories").len(),
            4
        );
        assert_eq!(output["realRunAuthorized"], false);
        assert_eq!(output["qualificationGranted"], false);
        let encoded = output.to_string().to_ascii_lowercase();
        for forbidden in [
            "104729",
            "130363",
            "155921",
            "provider",
            "model",
            "runtime",
            "gpu",
            "path",
            "prompt",
            "steps",
            "cfg",
            "sampler",
            "checkpoint",
        ] {
            assert!(
                !encoded.contains(forbidden),
                "leaked {forbidden}: {encoded}"
            );
        }

        let schema = sfx_stage_a_preparation_schema();
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["properties"]["expectedTrialCount"]["const"], 48);
        assert_eq!(schema["properties"]["realRunAuthorized"]["const"], false);
        assert!(
            tool_definitions()
                .as_array()
                .expect("tools")
                .iter()
                .any(|tool| tool["name"] == "get_sfx_stage_a_preparation")
        );
    }

    #[test]
    fn sfx_tool_schema_matches_application_list_budgets_and_use_case_conditions() {
        let schema = sfx_production_request_schema();
        let intent = &schema["properties"]["intent"];
        let design = &intent["properties"]["design"]["properties"];
        assert_eq!(design["materials"]["maxItems"], 8);
        assert_eq!(design["desiredTimbre"]["maxItems"], 12);
        assert_eq!(design["recognitionCues"]["maxItems"], 8);
        assert_eq!(
            intent["properties"]["constraints"]["properties"]["forbiddenArtifacts"]["maxItems"],
            16
        );
        assert_eq!(intent["allOf"].as_array().expect("conditions").len(), 3);
        let pattern = design["source"]["pattern"].as_str().expect("text pattern");
        for forbidden in ["[Hh][Tt]", "\\.\\.", ";&|`$<>", "\\s*(?:/"] {
            assert!(pattern.contains(forbidden), "missing {forbidden}");
        }
    }

    #[test]
    fn sfx_public_job_projection_redacts_paths_provider_and_runtime_facts() {
        let state = JobState {
            job_id: JobId::parse("sfx-job-public-redaction").expect("job id"),
            context: None,
            kind: GenerationJobKind::Sfx,
            status: JobStatus::Succeeded,
            progress: 1.0,
            stage: "private provider stage C:\\models".to_owned(),
            result: Some(JobResult {
                wav_path: PathBuf::from("C:\\private\\candidate.wav"),
                delivered_artifact: None,
                sample_rate_hz: 48_000,
                channels: 2,
                sample_width_bits: 24,
                frames: 48_000,
                bytes: 288_044,
                sha256: "a".repeat(64),
                engine: "private-engine".to_owned(),
                elapsed_seconds: 1.0,
                generation_seconds: 1.0,
                gpu_peak_allocated_bytes: 1,
                gpu_peak_reserved_bytes: 2,
                gpu_name: "private-gpu".to_owned(),
                runtime_revision: "private-runtime".to_owned(),
                model_revision: "private-model".to_owned(),
                mastering: None,
            }),
            error: Some(JobError {
                code: "SFX_TEST".to_owned(),
                message: "C:\\private\\error".to_owned(),
            }),
        };
        let public = public_job_state_json(state).expect("public projection");
        assert_eq!(public["stage"], "succeeded");
        assert_eq!(public["result"]["candidateArtifactAvailable"], true);
        assert_eq!(public["error"], json!({ "code": "SFX_TEST" }));
        let encoded = public.to_string();
        for private in [
            "private",
            "wavPath",
            "engine",
            "gpuName",
            "runtimeRevision",
            "modelRevision",
            "sha256",
        ] {
            assert!(!encoded.contains(private), "leaked {private}: {encoded}");
        }
        assert!(require_public_waveform_job_kind(GenerationJobKind::Music).is_ok());
        assert_eq!(
            require_public_waveform_job_kind(GenerationJobKind::Sfx)
                .expect_err("SFX waveform must require blind token")
                .code,
            "SFX_REVIEW_TOKEN_REQUIRED"
        );
    }

    #[test]
    fn v2_music_tools_replace_legacy_music_tools_and_reject_runtime_controls() {
        let tools = tool_definitions();
        let names = tools
            .as_array()
            .expect("tool definitions")
            .iter()
            .map(|tool| tool["name"].as_str().expect("tool name"))
            .collect::<Vec<_>>();
        for name in [
            "preview_music_arrangement_v2",
            "submit_music_v2",
            "submit_expert_music_v2",
            "list_music_candidates_v2",
            "submit_sfx_production",
            "get_sfx_production_route_overview",
            "list_sfx_review_batches",
        ] {
            assert!(names.contains(&name), "missing {name}");
        }
        for legacy in [
            "generate_music",
            "submit_music_job",
            "submit_expert_music_job",
            "generate_sfx",
        ] {
            assert!(!names.contains(&legacy), "legacy tool leaked: {legacy}");
        }
        let invalid = decode_arguments::<McpMusicGenerationRequestV2>(json!({
            "schemaVersion": "2.0.0", "requestId": "music-request-v2-0123456789abcdef",
            "projectId": "550e8400-e29b-41d4-a716-446655440000", "productMode": "expert",
            "styleProfileId": "rock-balanced-v1", "qualityPolicy": "candidate_only",
            "renderScope": "full_song", "renderTarget": null, "densityProfileId": "balanced-v1",
            "intentionalMinimalReason": null, "vocalPerformance": {"presence":"instrumental","delivery":null,"foregroundPriority":"none"},
            "advancedControls": null, "arrangementContractVersion": "1.0.0", "durationFrames": 48000,
            "description": "test", "lyrics": null, "referenceUse": {"assetId":null,"scope":"none"},
            "parentCandidateSha256": null, "seed": 9
        }));
        assert!(
            invalid.is_err(),
            "legacy/runtime fields must fail at MCP v2 boundary"
        );

        let canonical = json!({
            "schemaVersion": "2.0.0", "requestId": "music-request-v2-0123456789abcdef",
            "projectId": "550e8400-e29b-41d4-a716-446655440000", "productMode": "expert",
            "styleProfileId": "rock-balanced-v1", "qualityPolicy": "candidate_only",
            "renderScope": "full_song", "renderTarget": null, "densityProfileId": "balanced-v1",
            "intentionalMinimalReason": null, "vocalPerformance": {"presence":"instrumental","delivery":null,"foregroundPriority":"none"},
            "advancedControls": null, "arrangementContractVersion": "1.0.0", "durationFrames": 48000,
            "description": "test", "lyrics": null, "referenceUse": {"assetId":null,"scope":"none"},
            "parentCandidateSha256": null
        });
        for private_or_authority_field in [
            "executionAdmission",
            "routeAssessment",
            "ready",
            "dependencyFingerprintSha256",
            "referenceSnapshot",
            "modelRoot",
            "authority",
        ] {
            let mut injected = canonical.clone();
            injected
                .as_object_mut()
                .expect("MCP request object")
                .insert(
                    private_or_authority_field.to_owned(),
                    json!("caller-controlled"),
                );
            assert!(
                decode_arguments::<McpMusicGenerationRequestV2>(injected).is_err(),
                "{private_or_authority_field} must not cross the MCP v2 request boundary"
            );
        }
    }

    #[test]
    fn sfx_production_mcp_wire_rejects_every_legacy_provider_control() {
        let request = json!({
            "schemaVersion":"1.0.0","requestId":"sfx-request-01","workflowId":null,"candidateCount":2,
            "intent":{"schemaVersion":"1.0.0","intentId":"sfx-intent-01","eventKey":"ui.enter","locale":"zh-CN","category":"ui","useCase":"one_shot",
            "design":{"source":"soft bell","action":"single rising confirmation","object":"game interface","materials":["warm bell"],"energyCharacter":null,"temporal":{"onset":"rounded","body":"two notes","tail":"short decay","targetMs":900,"loop":false},"perspective":"close centered","space":"dry","desiredTimbre":["warm"],"recognitionCues":["rising pair"]},
            "constraints":{"forbiddenArtifacts":["speech"],"speech":"forbidden","music":"forbidden"},"layerRoles":["transient","body"],"masteringProfile":"ui_tonal_soft","humanReviewRequired":true}
        });
        decode_arguments::<McpSfxProductionRequestV1>(request.clone()).expect("strict SFX request");
        for key in [
            "prompt",
            "negative",
            "seed",
            "steps",
            "cfg",
            "providerId",
            "modelPath",
        ] {
            let mut changed = request.clone();
            changed[key] = json!(1);
            assert!(
                decode_arguments::<McpSfxProductionRequestV1>(changed).is_err(),
                "{key}"
            );
        }
        let mut missing_nullable = request.clone();
        missing_nullable
            .as_object_mut()
            .expect("request object")
            .remove("workflowId");
        assert!(decode_arguments::<McpSfxProductionRequestV1>(missing_nullable).is_err());

        for changed in [
            {
                let mut changed = request.clone();
                changed["candidateCount"] = Value::Null;
                changed
            },
            {
                let mut changed = request.clone();
                changed["intent"]["category"] = json!("UI");
                changed
            },
            {
                let mut changed = request.clone();
                changed["intent"]["useCase"] = json!("One_Shot");
                changed
            },
            {
                let mut changed = request.clone();
                changed["intent"]["design"]["futureField"] = json!(true);
                changed
            },
            {
                let mut changed = request.clone();
                changed["intent"]["design"]["temporal"]["targetMs"] = Value::Null;
                changed
            },
        ] {
            assert!(
                decode_arguments::<McpSfxProductionRequestV1>(changed).is_err(),
                "missing/null/casing/nested future mutation crossed MCP"
            );
        }
    }

    #[test]
    fn model_runtime_error_wrappers_keep_machine_readable_admission_context() {
        let model_runtime_error = ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackNotInstalled,
            "acestep-1.5-music",
            ModelRuntimeCapability::Music,
            "unpack the music ModelPack into the configured directory",
        );
        let responses = [
            tool_error(ToolFailure::from(model_runtime_error.clone())),
            tool_error(ToolFailure::from(GenerationError::ModelRuntime(
                model_runtime_error.clone(),
            ))),
            tool_error(ToolFailure::from(MusicGenerationEntryError::ModelRuntime(
                model_runtime_error,
            ))),
        ];

        for response in responses {
            let value = &response["structuredContent"];
            assert_eq!(value["code"], "MODELPACK_NOT_INSTALLED");
            assert!(
                value["message"]
                    .as_str()
                    .is_some_and(|message| !message.is_empty())
            );
            assert_eq!(value["packId"], "acestep-1.5-music");
            assert_eq!(value["capability"], "music");
            assert!(
                value["guidance"]
                    .as_str()
                    .is_some_and(|guidance| !guidance.is_empty())
            );
            let text: Value = serde_json::from_str(
                response["content"][0]["text"]
                    .as_str()
                    .expect("MCP tool error JSON text"),
            )
            .expect("parse MCP tool error text");
            assert_eq!(text, value.clone());
        }

        let generic = tool_error(ToolFailure::from(GenerationError::InvalidParams {
            field: "prompt",
            message: "must not be empty".to_owned(),
        }));
        assert!(generic["structuredContent"].get("packId").is_none());
        assert!(generic["structuredContent"].get("capability").is_none());
        assert!(generic["structuredContent"].get("guidance").is_none());
    }

    #[test]
    fn route_overview_nested_wire_projection_uses_only_camel_case() {
        let render_target = music_route_render_target_json(&RenderTarget {
            section_id: "chorus_1".to_owned(),
            role: Some(ArrangementRole::Harmony),
        });
        let vocal = music_route_vocal_performance_json(&VocalPerformance {
            presence: VocalPresence::LeadVocal,
            delivery: Some(VocalDelivery::Clear),
            foreground_priority: VocalForegroundPriority::High,
        });
        let advanced = music_route_advanced_controls_json(&AdvancedControls {
            steps: 64,
            guidance_milli: 8_000,
            bpm: Some(112),
            key_signature: Some(KeySignature {
                tonic: Tonic::D,
                mode: KeyMode::Minor,
            }),
            time_signature: TimeSignature {
                numerator: 4,
                denominator: 4,
            },
            lm_thinking: true,
        });
        let nested = json!({
            "renderTarget": render_target,
            "vocalPerformance": vocal,
            "advancedControls": advanced,
        });
        assert_eq!(
            nested,
            json!({
                "renderTarget": { "sectionId": "chorus_1", "role": "harmony" },
                "vocalPerformance": { "presence": "lead_vocal", "delivery": "clear", "foregroundPriority": "high" },
                "advancedControls": {
                    "steps": 64,
                    "guidanceMilli": 8_000,
                    "bpm": 112,
                    "keySignature": { "tonic": "D", "mode": "minor" },
                    "timeSignature": { "numerator": 4, "denominator": 4 },
                    "lmThinking": true,
                },
            })
        );
        let serialized = nested.to_string();
        for snake_case in [
            "section_id",
            "foreground_priority",
            "guidance_milli",
            "key_signature",
            "time_signature",
        ] {
            assert!(
                !serialized.contains(snake_case),
                "MCP route overview must not leak {snake_case}"
            );
        }
    }

    #[test]
    fn production_composition_starts_when_every_modelpack_is_missing() {
        let root = claim_startup_test_root();
        let portable_root = root.join("portable");
        fs::create_dir_all(portable_root.join("runtime")).expect("portable runtime directory");
        fs::create_dir_all(portable_root.join("workers")).expect("portable workers directory");
        fs::create_dir_all(portable_root.join("modelpacks")).expect("portable ModelPack directory");
        let executable = portable_root.join("Timbre.exe");
        fs::write(&executable, b"portable MCP fixture").expect("portable executable");
        let runtime_paths = RuntimePaths::resolve_with_explicit_inputs(
            &root.join("missing-source-checkout"),
            Some(&executable),
            None,
            None,
        )
        .expect("resolve portable runtime paths without a source checkout");
        let server = McpServer::production_with_runtime_paths(runtime_paths, BTreeMap::new())
            .expect("MCP production composition must not require a ModelPack");

        let overview = server
            .model_runtime
            .get_model_runtime_overview()
            .expect("missing ModelPacks are a readable runtime state");
        assert_eq!(overview.mode, ModelRuntimeMode::Portable);
        assert!(!overview.music_ready);
        assert!(!overview.sound_effects_ready);
        assert!(
            overview
                .packs
                .iter()
                .all(|pack| pack.status == timbre_application::ModelPackRuntimeStatus::Missing)
        );

        let capabilities = server
            .call_tool("get_capabilities", json!({}))
            .expect("production capability overview");
        let public_routes =
            capabilities["generation"]["music"]["routeReadiness"]["publicExpertCandidateProfiles"]
                .as_array()
                .expect("seven production public expert routes");
        assert_eq!(public_routes.len(), 7);
        assert!(public_routes.iter().all(|entry| {
            entry["status"] == "blocked"
                && entry["lmThinking"] == true
                && entry["visibility"] == "public"
                && entry.get("executionAdmission").is_none()
        }));

        let error = server
            .call_tool("generate_music", json!({}))
            .expect_err("removed legacy music tool must remain unknown");
        assert_eq!(error.code, "MCP_TOOL_NOT_FOUND");
        assert!(server.generation_service.list_jobs().is_empty());

        drop(server);
        fs::remove_dir_all(root).expect("remove isolated runtime root");
    }

    fn claim_startup_test_root() -> PathBuf {
        for _ in 0..10_000 {
            let candidate = std::env::temp_dir().join(format!(
                "timbre-mcp-no-model-startup-{}-{}",
                std::process::id(),
                STARTUP_TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed),
            ));
            match fs::create_dir(&candidate) {
                Ok(()) => return candidate,
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!(
                    "atomically claim isolated MCP startup root {}: {error}",
                    candidate.display()
                ),
            }
        }
        panic!("exhausted isolated MCP startup root candidates");
    }
}
