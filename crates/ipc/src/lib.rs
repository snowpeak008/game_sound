#![doc = "Typed IPC boundary for desktop commands."]

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use timbre_application::{
    AdvancedControls, AiProvider, AiProviderError, AiProviderService, AppInfo, AppInfoError,
    AppService, ArrangementRole, DensityProfileId, ExpertGenerationError, ExpertGenerationService,
    GenerationError, GenerationJobKind, GenerationService, JobId, JobState, JobStatus, KeyMode,
    KeySignature, ModelRuntimeCapability, ModelRuntimeError, ModelRuntimeOverview,
    ModelRuntimePort, MusicArrangementCandidateProjectionV2,
    MusicArrangementDeliveryConflictPolicyV1, MusicArrangementDeliveryV1, MusicArrangementError,
    MusicArrangementOrchestrationContextV1, MusicArrangementPreviewSectionV2,
    MusicArrangementPreviewV2, MusicGenerationEntryError, MusicGenerationEntryService,
    MusicGenerationRequestV2, MusicGenerationSubmissionV2, MusicRouteOverviewEntryV1,
    MusicRouteOverviewPort, MusicRouteOverviewV1, ProductMode, QualityPolicy, ReferenceScope,
    ReferenceUse, RenderScope, RenderTarget, RoleContract, SectionRoles, SfxBlindReviewPackageV1,
    SfxCandidateReviewError, SfxCandidateReviewService, SfxCategory, SfxCompositionCommandV1,
    SfxCompositionRevisionV1, SfxDesignConstraints, SfxDesignIntent, SfxHumanPromotionRevisionV1,
    SfxHumanPromotionSubmissionV1, SfxHumanReviewSubmissionV1, SfxLayerRequestCommandV1,
    SfxLayerRequestPlanV1, SfxLayerRole, SfxMasteringComparisonSetV1, SfxMasteringVariantCommandV1,
    SfxMasteringVariantV1, SfxMusicPolicy, SfxPostproductionError, SfxPostproductionProjectionV1,
    SfxPostproductionService, SfxProductionBatchReceiptV1, SfxProductionCategoryReadinessV1,
    SfxProductionEntryError, SfxProductionEntryService, SfxProductionIntentV1,
    SfxProductionMasteringProfile, SfxProductionProviderAvailabilityV1, SfxProductionRequestV1,
    SfxProductionRouteOverviewV1, SfxProviderPlanningFailure, SfxQualificationPreparationService,
    SfxReviewAudioPayloadV1, SfxReviewBatchProjectionV1, SfxSpeechPolicy,
    SfxStageACategoryPreparationV1, SfxStageAPreparationV1, SfxTemporalIntent, SfxUseCase,
    StyleProfileId, SystemInteractionCandidateDecisionConfidence,
    SystemInteractionCandidateDevelopmentOverviewV1, SystemInteractionCandidateDevelopmentService,
    SystemInteractionCandidateHumanReviewV1, SystemInteractionCandidatePipelineError,
    SystemInteractionCandidateQualityTier, SystemInteractionCandidateReviewPackItemV1,
    SystemInteractionCandidateReviewPackManifestV1, SystemInteractionCustomTemplateV1,
    SystemInteractionEventId, SystemInteractionLocale, SystemInteractionProductionBindingKind,
    SystemInteractionProductionCellTargetV1, SystemInteractionProductionRegistryRevisionProposalV1,
    SystemInteractionProductionRevisionService, SystemInteractionResolutionEngine,
    SystemInteractionReviewedCandidateAssetReceiptV1, SystemInteractionStandardTemplateV1,
    SystemInteractionTemplateAssetReceiptV1, SystemInteractionTemplateAssetService,
    SystemInteractionTemplateError, SystemInteractionTemplateMode,
    SystemInteractionTemplateRequestV1, SystemInteractionTemplateResolutionV1,
    SystemInteractionTemplateService, TimeSignature, Tonic, VocalDelivery, VocalForegroundPriority,
    VocalPerformance, VocalPresence, WaveformError, WaveformService, select_ai_provider,
};

pub struct AppState {
    app_service: AppService,
    ai_provider_service: AiProviderService,
    expert_generation_service: ExpertGenerationService,
    music_generation_entry_service: MusicGenerationEntryService,
    generation_service: GenerationService,
    sfx_production_entry_service: SfxProductionEntryService,
    sfx_candidate_review_service: SfxCandidateReviewService,
    system_interaction_template_service: SystemInteractionTemplateService,
    system_interaction_template_asset_service: Option<SystemInteractionTemplateAssetService>,
    system_interaction_candidate_development_service:
        Option<SystemInteractionCandidateDevelopmentService>,
    system_interaction_production_revision_service:
        Option<SystemInteractionProductionRevisionService>,
    sfx_postproduction_service: Option<SfxPostproductionService>,
    waveform_service: WaveformService,
    model_runtime: Arc<dyn ModelRuntimePort>,
    music_route_overview: Arc<dyn MusicRouteOverviewPort>,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AppState")
            .field("app_service", &self.app_service)
            .field("ai_provider_service", &self.ai_provider_service)
            .field("expert_generation_service", &self.expert_generation_service)
            .field(
                "music_generation_entry_service",
                &self.music_generation_entry_service,
            )
            .field("generation_service", &self.generation_service)
            .field(
                "sfx_production_entry_service",
                &self.sfx_production_entry_service,
            )
            .field(
                "sfx_candidate_review_service",
                &self.sfx_candidate_review_service,
            )
            .field(
                "sfx_postproduction_configured",
                &self.sfx_postproduction_service.is_some(),
            )
            .field("waveform_service", &self.waveform_service)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoDto {
    name: String,
    version: String,
    sample_rate_hz: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxProductionRequestV1Dto {
    schema_version: String,
    request_id: String,
    #[serde(deserialize_with = "required_nullable")]
    workflow_id: Option<String>,
    candidate_count: u8,
    intent: SfxProductionIntentV1Dto,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxProductionIntentV1Dto {
    schema_version: String,
    intent_id: String,
    event_key: String,
    locale: timbre_application::SfxIntentLocale,
    category: SfxCategory,
    use_case: SfxUseCase,
    design: SfxProductionDesignIntentDto,
    constraints: SfxProductionDesignConstraintsDto,
    layer_roles: Vec<SfxLayerRole>,
    mastering_profile: SfxProductionMasteringProfile,
    human_review_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxProductionDesignIntentDto {
    source: String,
    action: String,
    object: String,
    materials: Vec<String>,
    #[serde(deserialize_with = "required_nullable")]
    energy_character: Option<String>,
    temporal: SfxProductionTemporalIntentDto,
    perspective: String,
    space: String,
    desired_timbre: Vec<String>,
    recognition_cues: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxProductionTemporalIntentDto {
    onset: String,
    body: String,
    tail: String,
    target_ms: u32,
    r#loop: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxProductionDesignConstraintsDto {
    forbidden_artifacts: Vec<String>,
    speech: SfxSpeechPolicy,
    music: SfxMusicPolicy,
}

impl From<SfxProductionRequestV1Dto> for SfxProductionRequestV1 {
    fn from(value: SfxProductionRequestV1Dto) -> Self {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxProductionCandidateReceiptV1Dto {
    candidate_index: u8,
    job_id: JobId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxProductionBatchReceiptV1Dto {
    schema_version: String,
    request_id: String,
    request_fingerprint_sha256: String,
    candidate_count: u8,
    candidates: Vec<SfxProductionCandidateReceiptV1Dto>,
    idempotent_replay: bool,
    human_review_required: bool,
    qualification_granted: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionTemplateRequestV1Dto {
    schema_version: String,
    request_id: String,
    mode: SystemInteractionTemplateMode,
    #[serde(deserialize_with = "required_nullable")]
    standard: Option<SystemInteractionStandardTemplateV1Dto>,
    #[serde(deserialize_with = "required_nullable")]
    custom: Option<SystemInteractionCustomTemplateV1Dto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SystemInteractionStandardTemplateV1Dto {
    event_id: SystemInteractionEventId,
    style_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SystemInteractionCustomTemplateV1Dto {
    description: String,
    locale: SystemInteractionLocale,
}

impl From<SystemInteractionTemplateRequestV1Dto> for SystemInteractionTemplateRequestV1 {
    fn from(value: SystemInteractionTemplateRequestV1Dto) -> Self {
        Self {
            schema_version: value.schema_version,
            request_id: value.request_id,
            mode: value.mode,
            standard: value
                .standard
                .map(|standard| SystemInteractionStandardTemplateV1 {
                    event_id: standard.event_id,
                    style_id: standard.style_id,
                }),
            custom: value
                .custom
                .map(|custom| SystemInteractionCustomTemplateV1 {
                    description: custom.description,
                    locale: custom.locale,
                }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionTemplateResolutionV1Dto {
    schema_version: String,
    request_id: String,
    mode: SystemInteractionTemplateMode,
    event_id: SystemInteractionEventId,
    style_id: String,
    resolution_engine: SystemInteractionResolutionEngine,
    registry_payload_sha256: String,
    qualification_payload_sha256: String,
    event_qualification_payload_sha256: String,
    event_style_override_payload_sha256: String,
    event_style_expansion_payload_sha256: String,
    reviewed_anchor_expansion_payload_sha256: String,
    cross_style_semantic_scope_payload_sha256: String,
    sound_expression_authority_payload_sha256: String,
    sonic_family_authority_payload_sha256: String,
    production_ready: bool,
    suite_style_standard_granted: bool,
    raw_dsp_controls_exposed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionTemplateAssetReceiptV1Dto {
    schema_version: String,
    request_id: String,
    event_id: SystemInteractionEventId,
    style_id: String,
    asset_id: String,
    media_sha256: String,
    bytes: u64,
    frame_count: u64,
    sample_rate_hz: u32,
    channels: u16,
    sample_width_bits: u16,
    production_cell_registry_sha256: String,
    production_binding_kind: SystemInteractionProductionBindingKind,
    event_score_sha256: Option<String>,
    project_revision: u64,
    idempotent_replay: bool,
}

impl From<SystemInteractionTemplateAssetReceiptV1> for SystemInteractionTemplateAssetReceiptV1Dto {
    fn from(value: SystemInteractionTemplateAssetReceiptV1) -> Self {
        Self {
            schema_version: value.schema_version,
            request_id: value.request_id,
            event_id: value.event_id,
            style_id: value.style_id,
            asset_id: value.asset_id,
            media_sha256: value.media_sha256,
            bytes: value.bytes,
            frame_count: value.frame_count,
            sample_rate_hz: value.sample_rate_hz,
            channels: value.channels,
            sample_width_bits: value.sample_width_bits,
            production_cell_registry_sha256: value.production_cell_registry_sha256,
            production_binding_kind: value.production_binding_kind,
            event_score_sha256: value.event_score_sha256,
            project_revision: value.project_revision,
            idempotent_replay: value.idempotent_replay,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateDevelopmentOverviewV1Dto {
    available: bool,
    renderer_source_sha256: String,
    supported_render_functions: Vec<String>,
    machine_preflight_required: bool,
    human_review_required: bool,
    automatic_production_qualification: bool,
}

impl From<SystemInteractionCandidateDevelopmentOverviewV1>
    for SystemInteractionCandidateDevelopmentOverviewV1Dto
{
    fn from(value: SystemInteractionCandidateDevelopmentOverviewV1) -> Self {
        Self {
            available: value.available,
            renderer_source_sha256: value.renderer_source_sha256,
            supported_render_functions: value.supported_render_functions,
            machine_preflight_required: value.machine_preflight_required,
            human_review_required: value.human_review_required,
            automatic_production_qualification: value.automatic_production_qualification,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidatePrepareRequestV1Dto {
    anchor_score_json: String,
    candidate_score_json: String,
    production_target: SystemInteractionProductionCellTargetV1,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionProductionRevisionProposalRequestV1Dto {
    reviewed_asset_id: String,
    production_target: SystemInteractionProductionCellTargetV1,
    expected_base_registry_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateReviewPackItemV1Dto {
    slot_id: String,
    candidate_event_id: String,
    candidate_score_sha256: String,
    candidate_wav_sha256: String,
    preflight_receipt_sha256: String,
}

impl From<SystemInteractionCandidateReviewPackItemV1>
    for SystemInteractionCandidateReviewPackItemV1Dto
{
    fn from(value: SystemInteractionCandidateReviewPackItemV1) -> Self {
        Self {
            slot_id: value.slot_id,
            candidate_event_id: value.candidate_event_id,
            candidate_score_sha256: value.candidate_score_sha256,
            candidate_wav_sha256: value.candidate_wav_sha256,
            preflight_receipt_sha256: value.preflight_receipt_sha256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateReviewPackManifestV1Dto {
    contract: String,
    package_id: String,
    package_sha256: String,
    theme_id: String,
    anchor_event_id: String,
    production_target: SystemInteractionProductionCellTargetV1,
    production_reachable: bool,
    items: Vec<SystemInteractionCandidateReviewPackItemV1Dto>,
}

impl From<SystemInteractionCandidateReviewPackManifestV1>
    for SystemInteractionCandidateReviewPackManifestV1Dto
{
    fn from(value: SystemInteractionCandidateReviewPackManifestV1) -> Self {
        Self {
            contract: value.contract,
            package_id: value.package_id,
            package_sha256: value.package_sha256,
            theme_id: value.theme_id,
            anchor_event_id: value.anchor_event_id,
            production_target: value.production_target,
            production_reachable: value.production_reachable,
            items: value.items.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionCandidateHumanReviewV1Dto {
    contract: String,
    review_id: String,
    reviewer_id: String,
    package_id: String,
    package_sha256: String,
    slot_id: String,
    candidate_score_sha256: String,
    candidate_wav_sha256: String,
    preflight_receipt_sha256: String,
    production_target: SystemInteractionProductionCellTargetV1,
    event_clarity: bool,
    causal_coherence: bool,
    comfort: bool,
    repetition_suitable: bool,
    production_usable: bool,
    theme_cohesive: bool,
    quality_tier: SystemInteractionCandidateQualityTier,
    decision_confidence: SystemInteractionCandidateDecisionConfidence,
    notes: String,
}

impl From<SystemInteractionCandidateHumanReviewV1Dto> for SystemInteractionCandidateHumanReviewV1 {
    fn from(value: SystemInteractionCandidateHumanReviewV1Dto) -> Self {
        Self {
            contract: value.contract,
            review_id: value.review_id,
            reviewer_id: value.reviewer_id,
            package_id: value.package_id,
            package_sha256: value.package_sha256,
            slot_id: value.slot_id,
            candidate_score_sha256: value.candidate_score_sha256,
            candidate_wav_sha256: value.candidate_wav_sha256,
            preflight_receipt_sha256: value.preflight_receipt_sha256,
            production_target: value.production_target,
            event_clarity: value.event_clarity,
            causal_coherence: value.causal_coherence,
            comfort: value.comfort,
            repetition_suitable: value.repetition_suitable,
            production_usable: value.production_usable,
            theme_cohesive: value.theme_cohesive,
            quality_tier: value.quality_tier,
            decision_confidence: value.decision_confidence,
            notes: value.notes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionReviewedCandidateAssetReceiptV1Dto {
    schema_version: String,
    theme_id: String,
    anchor_event_id: String,
    candidate_event_id: String,
    asset_id: String,
    media_sha256: String,
    anchor_score_sha256: String,
    candidate_score_sha256: String,
    engine_source_sha256: String,
    preflight_receipt_sha256: String,
    review_pack_sha256: String,
    human_review_sha256: String,
    project_revision: u64,
    idempotent_replay: bool,
    production_ready: bool,
    production_registry_update_required: bool,
}

impl From<SystemInteractionReviewedCandidateAssetReceiptV1>
    for SystemInteractionReviewedCandidateAssetReceiptV1Dto
{
    fn from(value: SystemInteractionReviewedCandidateAssetReceiptV1) -> Self {
        Self {
            schema_version: value.schema_version,
            theme_id: value.theme_id,
            anchor_event_id: value.anchor_event_id,
            candidate_event_id: value.candidate_event_id,
            asset_id: value.asset_id,
            media_sha256: value.media_sha256,
            anchor_score_sha256: value.anchor_score_sha256,
            candidate_score_sha256: value.candidate_score_sha256,
            engine_source_sha256: value.engine_source_sha256,
            preflight_receipt_sha256: value.preflight_receipt_sha256,
            review_pack_sha256: value.review_pack_sha256,
            human_review_sha256: value.human_review_sha256,
            project_revision: value.project_revision,
            idempotent_replay: value.idempotent_replay,
            production_ready: value.production_ready,
            production_registry_update_required: value.production_registry_update_required,
        }
    }
}

impl From<SystemInteractionTemplateResolutionV1> for SystemInteractionTemplateResolutionV1Dto {
    fn from(value: SystemInteractionTemplateResolutionV1) -> Self {
        Self {
            schema_version: value.schema_version,
            request_id: value.request_id,
            mode: value.mode,
            event_id: value.event_id,
            style_id: value.style_id,
            resolution_engine: value.resolution_engine,
            registry_payload_sha256: value.registry_payload_sha256,
            qualification_payload_sha256: value.qualification_payload_sha256,
            event_qualification_payload_sha256: value.event_qualification_payload_sha256,
            event_style_override_payload_sha256: value.event_style_override_payload_sha256,
            event_style_expansion_payload_sha256: value.event_style_expansion_payload_sha256,
            reviewed_anchor_expansion_payload_sha256: value
                .reviewed_anchor_expansion_payload_sha256,
            cross_style_semantic_scope_payload_sha256: value
                .cross_style_semantic_scope_payload_sha256,
            sound_expression_authority_payload_sha256: value
                .sound_expression_authority_payload_sha256,
            sonic_family_authority_payload_sha256: value.sonic_family_authority_payload_sha256,
            production_ready: value.production_ready,
            suite_style_standard_granted: value.suite_style_standard_granted,
            raw_dsp_controls_exposed: value.raw_dsp_controls_exposed,
        }
    }
}

impl From<SfxProductionBatchReceiptV1> for SfxProductionBatchReceiptV1Dto {
    fn from(value: SfxProductionBatchReceiptV1) -> Self {
        Self {
            schema_version: value.schema_version,
            request_id: value.request_id,
            request_fingerprint_sha256: value.request_fingerprint_sha256,
            candidate_count: value.candidate_count,
            candidates: value
                .candidates
                .into_iter()
                .map(|candidate| SfxProductionCandidateReceiptV1Dto {
                    candidate_index: candidate.candidate_index,
                    job_id: candidate.job_id,
                })
                .collect(),
            idempotent_replay: value.idempotent_replay,
            human_review_required: value.human_review_required,
            qualification_granted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxProductionCategoryReadinessV1Dto {
    category: SfxCategory,
    status: timbre_application::SfxProviderCategoryRouteStatus,
    qualification_report_id: Option<String>,
    qualification_report_sha256: Option<String>,
    qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxProductionRouteOverviewV1Dto {
    schema_version: String,
    availability: SfxProductionProviderAvailabilityV1,
    blocker_code: Option<String>,
    categories: Vec<SfxProductionCategoryReadinessV1Dto>,
    human_review_required: bool,
    qualification_granted: bool,
}

impl From<SfxProductionRouteOverviewV1> for SfxProductionRouteOverviewV1Dto {
    fn from(value: SfxProductionRouteOverviewV1) -> Self {
        Self {
            schema_version: value.schema_version,
            availability: value.availability,
            blocker_code: value.blocker_code,
            categories: value
                .categories
                .into_iter()
                .map(SfxProductionCategoryReadinessV1Dto::from)
                .collect(),
            human_review_required: value.human_review_required,
            qualification_granted: value.qualification_granted,
        }
    }
}

impl From<SfxProductionCategoryReadinessV1> for SfxProductionCategoryReadinessV1Dto {
    fn from(value: SfxProductionCategoryReadinessV1) -> Self {
        Self {
            category: value.category,
            status: value.status,
            qualification_report_id: value.qualification_report_id,
            qualification_report_sha256: value.qualification_report_sha256,
            qualification_granted: value.qualification_granted,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxStageACategoryPreparationV1Dto {
    category: SfxCategory,
    scenario_ids: Vec<String>,
    scenario_count: usize,
    trial_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxStageAPreparationV1Dto {
    schema_version: String,
    suite_id: String,
    suite_sha256: String,
    plan_id: String,
    plan_sha256: String,
    categories: Vec<SfxStageACategoryPreparationV1Dto>,
    strategy_count: usize,
    seed_count: usize,
    expected_trial_count: usize,
    blocker_codes: Vec<String>,
    real_run_authorized: bool,
    qualification_granted: bool,
}

impl From<SfxStageACategoryPreparationV1> for SfxStageACategoryPreparationV1Dto {
    fn from(value: SfxStageACategoryPreparationV1) -> Self {
        Self {
            category: value.category,
            scenario_ids: value.scenario_ids,
            scenario_count: value.scenario_count,
            trial_count: value.trial_count,
        }
    }
}

impl From<SfxStageAPreparationV1> for SfxStageAPreparationV1Dto {
    fn from(value: SfxStageAPreparationV1) -> Self {
        Self {
            schema_version: value.schema_version,
            suite_id: value.suite_id,
            suite_sha256: value.suite_sha256,
            plan_id: value.plan_id,
            plan_sha256: value.plan_sha256,
            categories: value
                .categories
                .into_iter()
                .map(SfxStageACategoryPreparationV1Dto::from)
                .collect(),
            strategy_count: value.strategy_count,
            seed_count: value.seed_count,
            expected_trial_count: value.expected_trial_count,
            blocker_codes: value.blocker_codes,
            real_run_authorized: value.real_run_authorized,
            qualification_granted: value.qualification_granted,
        }
    }
}

/// Explicit camelCase projection of the backend-owned route matrix. The desktop never derives
/// route readiness from `musicReady`, a ModelPack path, or local UI controls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicRouteOverviewDto {
    schema_version: String,
    generic_ace_single_mix_substrate: MusicRouteOverviewEntryDto,
    public_expert_candidate_profiles: Vec<MusicRouteOverviewEntryDto>,
    guarded_full_song_routes: Vec<MusicRouteOverviewEntryDto>,
    section_candidate_route: MusicRouteOverviewEntryDto,
    layer_candidate_route: MusicRouteOverviewEntryDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicRouteOverviewEntryDto {
    visibility: timbre_application::MusicRouteOverviewVisibilityV1,
    route_id: timbre_application::ArrangementRouteId,
    contract_version: String,
    resolver_version: String,
    profile_id: StyleProfileId,
    product_mode: ProductMode,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    render_target: Option<MusicRouteRenderTargetDto>,
    density_profile_id: timbre_application::DensityProfileId,
    vocal_performance: MusicRouteVocalPerformanceDto,
    advanced_controls: Option<MusicRouteAdvancedControlsDto>,
    lm_thinking: bool,
    reference_scope: ReferenceScope,
    status: timbre_application::ArrangementRouteStatus,
    required_components: Vec<timbre_application::ArrangementRouteComponentV1>,
    optional_components: Vec<timbre_application::ArrangementRouteComponentV1>,
    supported_reference_scopes: Vec<ReferenceScope>,
    candidate_only: bool,
    guarded_verified: bool,
    component_evidence: Vec<MusicRouteComponentEvidenceDto>,
    blockers: Vec<MusicRouteDiagnosticDto>,
    limitations: Vec<MusicRouteDiagnosticDto>,
    dependency_fingerprint_sha256: Option<String>,
}

/// Each route-overview nested object has an explicit wire projection. Application structs use
/// snake_case for private persistence and must never be embedded directly in the camelCase IPC
/// response, even when the current matrix currently returns `null` for a branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteRenderTargetDto {
    section_id: String,
    role: Option<ArrangementRole>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteVocalPerformanceDto {
    presence: VocalPresence,
    delivery: Option<VocalDelivery>,
    foreground_priority: VocalForegroundPriority,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteAdvancedControlsDto {
    steps: u16,
    guidance_milli: u32,
    bpm: Option<u16>,
    key_signature: Option<MusicRouteKeySignatureDto>,
    time_signature: MusicRouteTimeSignatureDto,
    lm_thinking: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteKeySignatureDto {
    tonic: Tonic,
    mode: KeyMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteTimeSignatureDto {
    numerator: u8,
    denominator: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteComponentEvidenceDto {
    component: timbre_application::ArrangementRouteComponentV1,
    state: timbre_application::ArrangementRouteComponentEvidenceStateV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicRouteDiagnosticDto {
    code: String,
    guidance: String,
}

/// Prompt-provider metadata returned to the frontend. The credential itself is
/// intentionally absent from every serializable IPC response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderDto {
    id: String,
    name: String,
    provider_type: timbre_application::AiProviderType,
    base_url: String,
    model: String,
    is_default: bool,
    has_api_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    code: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pack_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    capability: Option<ModelRuntimeCapability>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guidance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    profile_id: Option<StyleProfileId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    route: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quality_policy: Option<QualityPolicy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    render_scope: Option<RenderScope>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobIdDto {
    job_id: JobId,
}

fn required_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

/// Explicit camelCase transport DTO for the destructive v2 music request.  The application
/// authority remains snake_case and is assembled only by the mapper below.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicGenerationRequestV2Dto {
    schema_version: String,
    request_id: String,
    project_id: String,
    product_mode: ProductMode,
    style_profile_id: StyleProfileId,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    #[serde(deserialize_with = "required_nullable")]
    render_target: Option<RenderTargetDto>,
    density_profile_id: DensityProfileId,
    #[serde(deserialize_with = "required_nullable")]
    intentional_minimal_reason: Option<String>,
    vocal_performance: VocalPerformanceDto,
    #[serde(deserialize_with = "required_nullable")]
    advanced_controls: Option<AdvancedControlsDto>,
    arrangement_contract_version: String,
    duration_frames: u64,
    description: String,
    #[serde(deserialize_with = "required_nullable")]
    lyrics: Option<String>,
    reference_use: ReferenceUseDto,
    #[serde(deserialize_with = "required_nullable")]
    parent_candidate_sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RenderTargetDto {
    section_id: String,
    #[serde(deserialize_with = "required_nullable")]
    role: Option<ArrangementRole>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct VocalPerformanceDto {
    presence: VocalPresence,
    #[serde(deserialize_with = "required_nullable")]
    delivery: Option<VocalDelivery>,
    foreground_priority: VocalForegroundPriority,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AdvancedControlsDto {
    steps: u16,
    guidance_milli: u32,
    #[serde(deserialize_with = "required_nullable")]
    bpm: Option<u16>,
    #[serde(deserialize_with = "required_nullable")]
    key_signature: Option<KeySignatureDto>,
    time_signature: TimeSignatureDto,
    lm_thinking: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KeySignatureDto {
    tonic: Tonic,
    mode: KeyMode,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TimeSignatureDto {
    numerator: u8,
    denominator: u8,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReferenceUseDto {
    #[serde(deserialize_with = "required_nullable")]
    asset_id: Option<String>,
    scope: ReferenceScope,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicSubmissionV2Dto {
    request: MusicGenerationRequestV2Dto,
    #[serde(default)]
    context: Option<MusicOrchestrationContextV1Dto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExpertMusicSubmissionV2Dto {
    request: MusicGenerationRequestV2Dto,
    #[serde(default)]
    provider_id: Option<String>,
    #[serde(default)]
    context: Option<MusicOrchestrationContextV1Dto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicOrchestrationContextV1Dto {
    #[serde(deserialize_with = "required_nullable")]
    workflow_id: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    delivery: Option<MusicDeliveryV1Dto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicDeliveryV1Dto {
    root_id: String,
    relative_path: String,
    conflict_policy: MusicArrangementDeliveryConflictPolicyV1,
}

impl TryFrom<MusicGenerationRequestV2Dto> for MusicGenerationRequestV2 {
    type Error = MusicArrangementError;

    fn try_from(value: MusicGenerationRequestV2Dto) -> Result<Self, Self::Error> {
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

impl TryFrom<MusicOrchestrationContextV1Dto> for MusicArrangementOrchestrationContextV1 {
    type Error = MusicArrangementError;

    fn try_from(value: MusicOrchestrationContextV1Dto) -> Result<Self, Self::Error> {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicGenerationSubmissionV2Dto {
    request_id: String,
    candidate_id: String,
    job_reference: String,
    quality_status: timbre_application::MusicQualityStatus,
    idempotent_replay: bool,
}

impl From<MusicGenerationSubmissionV2> for MusicGenerationSubmissionV2Dto {
    fn from(value: MusicGenerationSubmissionV2) -> Self {
        Self {
            request_id: value.request_id,
            candidate_id: value.candidate_id,
            job_reference: value.job_reference,
            quality_status: value.quality_status,
            idempotent_replay: value.idempotent_replay,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicArrangementPreviewV2Dto {
    compiler_version: String,
    arrangement_plan_sha256: String,
    profile_id: StyleProfileId,
    render_scope: RenderScope,
    sections: Vec<MusicArrangementPreviewSectionV2Dto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct MusicArrangementPreviewSectionV2Dto {
    section_id: String,
    section_function: timbre_application::SectionFunction,
    start_frame: u64,
    end_frame: u64,
    roles: SectionRolesDto,
}

/// Explicit camelCase output projection: application persistence keeps these field names in
/// snake_case, while desktop transport must never obtain them through a serde naming accident.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct RoleContractDto {
    presence: timbre_application::RolePresence,
    activity: timbre_application::RoleActivity,
    register: timbre_application::RoleRegister,
    foreground_role: timbre_application::ForegroundRole,
    entry_method: timbre_application::EntryMethod,
    exit_method: timbre_application::ExitMethod,
}

impl From<RoleContract> for RoleContractDto {
    fn from(value: RoleContract) -> Self {
        Self {
            presence: value.presence,
            activity: value.activity,
            register: value.register,
            foreground_role: value.foreground_role,
            entry_method: value.entry_method,
            exit_method: value.exit_method,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SectionRolesDto {
    rhythm: RoleContractDto,
    bass: RoleContractDto,
    harmony: RoleContractDto,
    motif_countermelody: RoleContractDto,
    texture_space: RoleContractDto,
    transition_fill: RoleContractDto,
}

impl From<SectionRoles> for SectionRolesDto {
    fn from(value: SectionRoles) -> Self {
        Self {
            rhythm: value.rhythm.into(),
            bass: value.bass.into(),
            harmony: value.harmony.into(),
            motif_countermelody: value.motif_countermelody.into(),
            texture_space: value.texture_space.into(),
            transition_fill: value.transition_fill.into(),
        }
    }
}

impl From<MusicArrangementPreviewV2> for MusicArrangementPreviewV2Dto {
    fn from(value: MusicArrangementPreviewV2) -> Self {
        Self {
            compiler_version: value.compiler_version,
            arrangement_plan_sha256: value.arrangement_plan_sha256,
            profile_id: value.profile_id,
            render_scope: value.render_scope,
            sections: value
                .sections
                .into_iter()
                .map(MusicArrangementPreviewSectionV2Dto::from)
                .collect(),
        }
    }
}

impl From<MusicArrangementPreviewSectionV2> for MusicArrangementPreviewSectionV2Dto {
    fn from(value: MusicArrangementPreviewSectionV2) -> Self {
        Self {
            section_id: value.section_id,
            section_function: value.function,
            start_frame: value.start_frame,
            end_frame: value.end_frame,
            roles: value.roles.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicArrangementCandidateProjectionV2Dto {
    request_id: String,
    candidate_id: String,
    product_mode: ProductMode,
    style_profile_id: StyleProfileId,
    quality_policy: QualityPolicy,
    render_scope: RenderScope,
    density_profile_id: DensityProfileId,
    quality_status: timbre_application::MusicQualityStatus,
    dispatch_status: timbre_application::MusicArrangementDispatchStatusV1,
    job_reference: Option<String>,
    arrangement_plan_sha256: String,
}

impl From<MusicArrangementCandidateProjectionV2> for MusicArrangementCandidateProjectionV2Dto {
    fn from(value: MusicArrangementCandidateProjectionV2) -> Self {
        Self {
            request_id: value.request_id,
            candidate_id: value.candidate_id,
            product_mode: value.product_mode,
            style_profile_id: value.style_profile_id,
            quality_policy: value.quality_policy,
            render_scope: value.render_scope,
            density_profile_id: value.density_profile_id,
            quality_status: value.quality_status,
            dispatch_status: value.dispatch_status,
            job_reference: value.job_reference,
            arrangement_plan_sha256: value.arrangement_plan_sha256,
        }
    }
}

impl AppState {
    #[must_use]
    pub fn new(
        app_service: AppService,
        ai_provider_service: AiProviderService,
        expert_generation_service: ExpertGenerationService,
        music_generation_entry_service: MusicGenerationEntryService,
        generation_service: GenerationService,
        sfx_production_entry_service: SfxProductionEntryService,
        sfx_candidate_review_service: SfxCandidateReviewService,
        waveform_service: WaveformService,
        model_runtime: Arc<dyn ModelRuntimePort>,
        music_route_overview: Arc<dyn MusicRouteOverviewPort>,
    ) -> Self {
        Self {
            app_service,
            ai_provider_service,
            expert_generation_service,
            music_generation_entry_service,
            generation_service,
            sfx_production_entry_service,
            sfx_candidate_review_service,
            system_interaction_template_service: SystemInteractionTemplateService::new(),
            system_interaction_template_asset_service: None,
            system_interaction_candidate_development_service: None,
            system_interaction_production_revision_service: None,
            sfx_postproduction_service: None,
            waveform_service,
            model_runtime,
            music_route_overview,
        }
    }

    #[must_use]
    pub const fn app_service(&self) -> &AppService {
        &self.app_service
    }

    #[must_use]
    pub const fn ai_provider_service(&self) -> &AiProviderService {
        &self.ai_provider_service
    }

    #[must_use]
    pub const fn expert_generation_service(&self) -> &ExpertGenerationService {
        &self.expert_generation_service
    }

    #[must_use]
    pub const fn music_generation_entry_service(&self) -> &MusicGenerationEntryService {
        &self.music_generation_entry_service
    }

    #[must_use]
    pub const fn generation_service(&self) -> &GenerationService {
        &self.generation_service
    }

    #[must_use]
    pub const fn sfx_production_entry_service(&self) -> &SfxProductionEntryService {
        &self.sfx_production_entry_service
    }

    #[must_use]
    pub const fn sfx_candidate_review_service(&self) -> &SfxCandidateReviewService {
        &self.sfx_candidate_review_service
    }

    #[must_use]
    pub const fn system_interaction_template_service(&self) -> &SystemInteractionTemplateService {
        &self.system_interaction_template_service
    }

    #[must_use]
    pub fn with_system_interaction_template_asset_service(
        mut self,
        service: SystemInteractionTemplateAssetService,
    ) -> Self {
        self.system_interaction_template_asset_service = Some(service);
        self
    }

    #[must_use]
    pub fn system_interaction_template_asset_service(
        &self,
    ) -> Option<&SystemInteractionTemplateAssetService> {
        self.system_interaction_template_asset_service.as_ref()
    }

    #[must_use]
    pub fn with_system_interaction_candidate_development_service(
        mut self,
        service: SystemInteractionCandidateDevelopmentService,
    ) -> Self {
        self.system_interaction_candidate_development_service = Some(service);
        self
    }

    #[must_use]
    pub fn system_interaction_candidate_development_service(
        &self,
    ) -> Option<&SystemInteractionCandidateDevelopmentService> {
        self.system_interaction_candidate_development_service
            .as_ref()
    }

    #[must_use]
    pub fn with_system_interaction_production_revision_service(
        mut self,
        service: SystemInteractionProductionRevisionService,
    ) -> Self {
        self.system_interaction_production_revision_service = Some(service);
        self
    }

    #[must_use]
    pub fn system_interaction_production_revision_service(
        &self,
    ) -> Option<&SystemInteractionProductionRevisionService> {
        self.system_interaction_production_revision_service.as_ref()
    }

    #[must_use]
    pub fn with_sfx_postproduction_service(mut self, service: SfxPostproductionService) -> Self {
        self.sfx_postproduction_service = Some(service);
        self
    }

    #[must_use]
    pub fn sfx_postproduction_service(&self) -> Option<&SfxPostproductionService> {
        self.sfx_postproduction_service.as_ref()
    }

    #[must_use]
    pub const fn waveform_service(&self) -> &WaveformService {
        &self.waveform_service
    }

    #[must_use]
    pub fn model_runtime(&self) -> &dyn ModelRuntimePort {
        self.model_runtime.as_ref()
    }

    #[must_use]
    pub fn music_route_overview(&self) -> &dyn MusicRouteOverviewPort {
        self.music_route_overview.as_ref()
    }
}

impl From<AppInfo> for AppInfoDto {
    fn from(value: AppInfo) -> Self {
        Self {
            name: value.name().to_owned(),
            version: value.version().to_owned(),
            sample_rate_hz: value.sample_rate_hz(),
        }
    }
}

impl From<MusicRouteOverviewEntryV1> for MusicRouteOverviewEntryDto {
    fn from(value: MusicRouteOverviewEntryV1) -> Self {
        Self {
            visibility: value.visibility,
            route_id: value.route_id,
            contract_version: value.contract_version,
            resolver_version: value.resolver_version,
            profile_id: value.profile_id,
            product_mode: value.product_mode,
            quality_policy: value.quality_policy,
            render_scope: value.render_scope,
            render_target: value.render_target.map(|target| MusicRouteRenderTargetDto {
                section_id: target.section_id,
                role: target.role,
            }),
            density_profile_id: value.density_profile_id,
            vocal_performance: MusicRouteVocalPerformanceDto {
                presence: value.vocal_performance.presence,
                delivery: value.vocal_performance.delivery,
                foreground_priority: value.vocal_performance.foreground_priority,
            },
            advanced_controls: value.advanced_controls.map(|controls| {
                MusicRouteAdvancedControlsDto {
                    steps: controls.steps,
                    guidance_milli: controls.guidance_milli,
                    bpm: controls.bpm,
                    key_signature: controls.key_signature.map(|key| MusicRouteKeySignatureDto {
                        tonic: key.tonic,
                        mode: key.mode,
                    }),
                    time_signature: MusicRouteTimeSignatureDto {
                        numerator: controls.time_signature.numerator,
                        denominator: controls.time_signature.denominator,
                    },
                    lm_thinking: controls.lm_thinking,
                }
            }),
            lm_thinking: value.lm_thinking,
            reference_scope: value.reference_scope,
            status: value.status,
            required_components: value.required_components,
            optional_components: value.optional_components,
            supported_reference_scopes: value.supported_reference_scopes,
            candidate_only: value.candidate_only,
            guarded_verified: value.guarded_verified,
            component_evidence: value
                .component_evidence
                .into_iter()
                .map(|evidence| MusicRouteComponentEvidenceDto {
                    component: evidence.component,
                    state: evidence.state,
                })
                .collect(),
            blockers: value
                .blockers
                .into_iter()
                .map(|blocker| MusicRouteDiagnosticDto {
                    code: blocker.code.as_str().to_owned(),
                    guidance: blocker.guidance,
                })
                .collect(),
            limitations: value
                .limitations
                .into_iter()
                .map(|limitation| MusicRouteDiagnosticDto {
                    code: limitation.code.as_str().to_owned(),
                    guidance: limitation.guidance,
                })
                .collect(),
            dependency_fingerprint_sha256: value.dependency_fingerprint_sha256,
        }
    }
}

impl From<MusicRouteOverviewV1> for MusicRouteOverviewDto {
    fn from(value: MusicRouteOverviewV1) -> Self {
        Self {
            schema_version: value.schema_version,
            generic_ace_single_mix_substrate: value.generic_ace_single_mix_substrate.into(),
            public_expert_candidate_profiles: value
                .public_expert_candidate_profiles
                .into_iter()
                .map(MusicRouteOverviewEntryDto::from)
                .collect(),
            guarded_full_song_routes: value
                .guarded_full_song_routes
                .into_iter()
                .map(MusicRouteOverviewEntryDto::from)
                .collect(),
            section_candidate_route: value.section_candidate_route.into(),
            layer_candidate_route: value.layer_candidate_route.into(),
        }
    }
}

impl From<AiProvider> for AiProviderDto {
    fn from(provider: AiProvider) -> Self {
        Self {
            id: provider.id,
            name: provider.name,
            provider_type: provider.provider_type,
            base_url: provider.base_url,
            model: provider.model,
            is_default: provider.is_default,
            has_api_key: !provider.api_key.is_empty(),
        }
    }
}

impl From<AppInfoError> for CommandError {
    fn from(value: AppInfoError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<AiProviderError> for CommandError {
    fn from(value: AiProviderError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<ExpertGenerationError> for CommandError {
    fn from(value: ExpertGenerationError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<MusicArrangementError> for CommandError {
    fn from(error: MusicArrangementError) -> Self {
        Self {
            code: error.stable_code().to_owned(),
            message: error.to_string(),
            pack_id: None,
            capability: None,
            guidance: Some(error.metadata.guidance.clone()),
            profile_id: error.metadata.profile_id,
            route: error.metadata.route,
            quality_policy: error.metadata.quality_policy,
            render_scope: error.metadata.render_scope,
        }
    }
}

impl From<MusicGenerationEntryError> for CommandError {
    fn from(value: MusicGenerationEntryError) -> Self {
        if let Some(error) = value.model_runtime_error() {
            return Self::from(error.clone());
        }
        if let Some(error) = value.arrangement_error() {
            return Self {
                code: error.stable_code().to_owned(),
                message: error.to_string(),
                pack_id: None,
                capability: None,
                guidance: Some(error.metadata.guidance.clone()),
                profile_id: error.metadata.profile_id,
                route: error.metadata.route.clone(),
                quality_policy: error.metadata.quality_policy,
                render_scope: error.metadata.render_scope,
            };
        }
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<GenerationError> for CommandError {
    fn from(value: GenerationError) -> Self {
        match value {
            GenerationError::ModelRuntime(error) => Self::from(error),
            value => Self::generic(value.stable_code(), value.to_string()),
        }
    }
}

impl From<ModelRuntimeError> for CommandError {
    fn from(value: ModelRuntimeError) -> Self {
        Self {
            code: value.stable_code().to_owned(),
            message: value.to_string(),
            pack_id: Some(value.pack_id),
            capability: Some(value.capability),
            guidance: Some(value.guidance),
            profile_id: None,
            route: None,
            quality_policy: None,
            render_scope: None,
        }
    }
}

impl From<WaveformError> for CommandError {
    fn from(value: WaveformError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<SfxCandidateReviewError> for CommandError {
    fn from(value: SfxCandidateReviewError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<SfxPostproductionError> for CommandError {
    fn from(value: SfxPostproductionError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<SfxProductionEntryError> for CommandError {
    fn from(value: SfxProductionEntryError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<SystemInteractionTemplateError> for CommandError {
    fn from(value: SystemInteractionTemplateError) -> Self {
        Self::generic(value.stable_code(), value.to_string())
    }
}

impl From<SystemInteractionCandidatePipelineError> for CommandError {
    fn from(value: SystemInteractionCandidatePipelineError) -> Self {
        Self::generic(
            "SYSTEM_INTERACTION_CANDIDATE_PIPELINE_FAILED",
            value.to_string(),
        )
    }
}

impl From<SfxProviderPlanningFailure> for CommandError {
    fn from(value: SfxProviderPlanningFailure) -> Self {
        Self::generic(value.code, value.message)
    }
}

impl CommandError {
    fn generic(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            pack_id: None,
            capability: None,
            guidance: None,
            profile_id: None,
            route: None,
            quality_policy: None,
            render_scope: None,
        }
    }
}

impl From<JobId> for JobIdDto {
    fn from(job_id: JobId) -> Self {
        Self { job_id }
    }
}

fn app_info_response(app_service: &AppService) -> Result<AppInfoDto, CommandError> {
    app_service
        .get_app_info()
        .map(AppInfoDto::from)
        .map_err(CommandError::from)
}

fn get_model_runtime_overview_response(
    model_runtime: &dyn ModelRuntimePort,
) -> Result<ModelRuntimeOverview, CommandError> {
    model_runtime
        .get_model_runtime_overview()
        .map_err(CommandError::from)
}

fn get_music_route_overview_response(
    overview: &dyn MusicRouteOverviewPort,
) -> MusicRouteOverviewDto {
    overview.get_music_route_overview().into()
}

fn list_ai_providers_response(
    service: &AiProviderService,
) -> Result<Vec<AiProviderDto>, CommandError> {
    service
        .list()
        .map(|providers| providers.into_iter().map(AiProviderDto::from).collect())
        .map_err(CommandError::from)
}

fn add_ai_provider_response(
    service: &AiProviderService,
    provider: AiProvider,
) -> Result<AiProviderDto, CommandError> {
    service
        .add(provider)
        .map(AiProviderDto::from)
        .map_err(CommandError::from)
}

fn update_ai_provider_response(
    service: &AiProviderService,
    provider: AiProvider,
) -> Result<AiProviderDto, CommandError> {
    service
        .update(provider)
        .map(AiProviderDto::from)
        .map_err(CommandError::from)
}

fn remove_ai_provider_response(service: &AiProviderService, id: &str) -> Result<(), CommandError> {
    service.remove(id).map_err(CommandError::from)
}

fn set_default_ai_provider_response(
    service: &AiProviderService,
    id: &str,
) -> Result<AiProviderDto, CommandError> {
    service
        .set_default(id)
        .map(AiProviderDto::from)
        .map_err(CommandError::from)
}

fn test_prompt_provider_response(
    ai_provider_service: &AiProviderService,
    expert_generation_service: &ExpertGenerationService,
    id: &str,
) -> Result<(), CommandError> {
    let providers = ai_provider_service.list().map_err(CommandError::from)?;
    let provider = select_ai_provider(&providers, Some(id)).map_err(CommandError::from)?;
    expert_generation_service
        .test_prompt_writer(&provider)
        .map_err(CommandError::from)
}

fn preview_music_arrangement_v2_response(
    entry_service: &MusicGenerationEntryService,
    request: MusicGenerationRequestV2Dto,
) -> Result<MusicArrangementPreviewV2Dto, CommandError> {
    let request = MusicGenerationRequestV2::try_from(request).map_err(CommandError::from)?;
    entry_service
        .preview(&request)
        .map(MusicArrangementPreviewV2Dto::from)
        .map_err(CommandError::from)
}

fn submit_music_v2_response(
    entry_service: &MusicGenerationEntryService,
    submission: MusicSubmissionV2Dto,
) -> Result<MusicGenerationSubmissionV2Dto, CommandError> {
    let request =
        MusicGenerationRequestV2::try_from(submission.request).map_err(CommandError::from)?;
    let context = submission
        .context
        .map(MusicArrangementOrchestrationContextV1::try_from)
        .transpose()
        .map_err(CommandError::from)?;
    entry_service
        .submit(&request, context)
        .map(MusicGenerationSubmissionV2Dto::from)
        .map_err(CommandError::from)
}

fn submit_expert_music_v2_response(
    entry_service: &MusicGenerationEntryService,
    submission: ExpertMusicSubmissionV2Dto,
) -> Result<MusicGenerationSubmissionV2Dto, CommandError> {
    let request =
        MusicGenerationRequestV2::try_from(submission.request).map_err(CommandError::from)?;
    let context = submission
        .context
        .map(MusicArrangementOrchestrationContextV1::try_from)
        .transpose()
        .map_err(CommandError::from)?;
    entry_service
        .submit_expert(&request, submission.provider_id.as_deref(), context)
        .map(MusicGenerationSubmissionV2Dto::from)
        .map_err(CommandError::from)
}

fn list_music_candidates_v2_response(
    entry_service: &MusicGenerationEntryService,
) -> Result<Vec<MusicArrangementCandidateProjectionV2Dto>, CommandError> {
    entry_service
        .list_candidates()
        .map(|candidates| {
            candidates
                .into_iter()
                .map(MusicArrangementCandidateProjectionV2Dto::from)
                .collect()
        })
        .map_err(CommandError::from)
}

fn submit_sfx_production_response(
    service: &SfxProductionEntryService,
    request: SfxProductionRequestV1Dto,
) -> Result<SfxProductionBatchReceiptV1Dto, CommandError> {
    service
        .submit(request.into())
        .map(SfxProductionBatchReceiptV1Dto::from)
        .map_err(CommandError::from)
}

fn get_sfx_production_route_overview_response(
    service: &SfxProductionEntryService,
) -> Result<SfxProductionRouteOverviewV1Dto, CommandError> {
    service
        .route_overview()
        .map(SfxProductionRouteOverviewV1Dto::from)
        .map_err(CommandError::from)
}

fn get_sfx_stage_a_preparation_response() -> Result<SfxStageAPreparationV1Dto, CommandError> {
    SfxQualificationPreparationService::from_embedded_suite()
        .map(|service| service.public_preparation().clone().into())
        .map_err(|error| {
            CommandError::generic("SFX_STAGE_A_PREPARATION_INVALID", error.to_string())
        })
}

fn resolve_system_interaction_template_response(
    service: &SystemInteractionTemplateService,
    request: SystemInteractionTemplateRequestV1Dto,
) -> Result<SystemInteractionTemplateResolutionV1Dto, CommandError> {
    service
        .resolve(&request.into())
        .map(SystemInteractionTemplateResolutionV1Dto::from)
        .map_err(CommandError::from)
}

fn render_system_interaction_template_audio_response(
    service: &SystemInteractionTemplateService,
    request: SystemInteractionTemplateRequestV1Dto,
) -> Result<tauri::ipc::Response, CommandError> {
    service
        .render(&request.into())
        .map(|rendered| tauri::ipc::Response::new(rendered.wav_bytes))
        .map_err(CommandError::from)
}

fn require_system_interaction_template_asset_service(
    state: &AppState,
) -> Result<&SystemInteractionTemplateAssetService, CommandError> {
    state
        .system_interaction_template_asset_service()
        .ok_or_else(|| {
            CommandError::generic(
                "SYSTEM_INTERACTION_ASSET_STORAGE_UNAVAILABLE",
                "managed system interaction project asset storage is not configured for this runtime",
            )
        })
}

fn save_system_interaction_template_asset_response(
    service: &SystemInteractionTemplateAssetService,
    request: SystemInteractionTemplateRequestV1Dto,
) -> Result<SystemInteractionTemplateAssetReceiptV1Dto, CommandError> {
    service
        .save(&request.into())
        .map(SystemInteractionTemplateAssetReceiptV1Dto::from)
        .map_err(CommandError::from)
}

fn require_system_interaction_candidate_development_service(
    state: &AppState,
) -> Result<&SystemInteractionCandidateDevelopmentService, CommandError> {
    state
        .system_interaction_candidate_development_service()
        .ok_or_else(|| {
            CommandError::generic(
                "SYSTEM_INTERACTION_CANDIDATE_DEVELOPMENT_UNAVAILABLE",
                "verified system interaction candidate development is not configured for this runtime",
            )
        })
}

fn get_system_interaction_candidate_development_overview_response(
    service: &SystemInteractionCandidateDevelopmentService,
) -> SystemInteractionCandidateDevelopmentOverviewV1Dto {
    service.overview().into()
}

fn prepare_system_interaction_candidate_review_response(
    service: &SystemInteractionCandidateDevelopmentService,
    request: SystemInteractionCandidatePrepareRequestV1Dto,
) -> Result<SystemInteractionCandidateReviewPackManifestV1Dto, CommandError> {
    service
        .prepare_review(
            &request.anchor_score_json,
            &request.candidate_score_json,
            request.production_target,
        )
        .map(Into::into)
        .map_err(CommandError::from)
}

fn get_system_interaction_candidate_review_audio_response(
    service: &SystemInteractionCandidateDevelopmentService,
    package_sha256: &str,
    slot_id: &str,
) -> Result<tauri::ipc::Response, CommandError> {
    service
        .read_review_audio(package_sha256, slot_id)
        .map(tauri::ipc::Response::new)
        .map_err(CommandError::from)
}

fn submit_system_interaction_candidate_human_review_response(
    service: &SystemInteractionCandidateDevelopmentService,
    submission: SystemInteractionCandidateHumanReviewV1Dto,
) -> Result<SystemInteractionReviewedCandidateAssetReceiptV1Dto, CommandError> {
    service
        .submit_human_review(submission.into())
        .map(Into::into)
        .map_err(CommandError::from)
}

fn require_system_interaction_production_revision_service(
    state: &AppState,
) -> Result<&SystemInteractionProductionRevisionService, CommandError> {
    state
        .system_interaction_production_revision_service()
        .ok_or_else(|| {
            CommandError::generic(
                "SYSTEM_INTERACTION_PRODUCTION_REVISION_UNAVAILABLE",
                "source-control-only system interaction production revision proposals are not configured for this runtime",
            )
        })
}

fn build_system_interaction_production_registry_revision_proposal_response(
    service: &SystemInteractionProductionRevisionService,
    request: SystemInteractionProductionRevisionProposalRequestV1Dto,
) -> Result<SystemInteractionProductionRegistryRevisionProposalV1, CommandError> {
    service
        .build_proposal(
            &request.reviewed_asset_id,
            request.production_target,
            &request.expected_base_registry_sha256,
        )
        .map_err(CommandError::from)
}

fn get_job_response(
    generation_service: &GenerationService,
    job_id: &JobId,
) -> Result<Value, CommandError> {
    generation_service
        .get_job(job_id)
        .map(public_job_state_json)
        .map_err(CommandError::from)
}

fn list_jobs_response(generation_service: &GenerationService) -> Vec<Value> {
    generation_service
        .list_jobs()
        .into_iter()
        .map(public_job_state_json)
        .collect()
}

fn get_project_overview_response(generation_service: &GenerationService) -> Value {
    let overview = generation_service.get_project_overview();
    json!({
        "projectId": overview.project_id,
        "displayName": overview.display_name,
        "revision": overview.revision,
        "generatedAssets": overview.generated_assets,
        "recentJob": overview.recent_job.map(public_job_state_json),
    })
}

fn cancel_job_response(
    generation_service: &GenerationService,
    job_id: &JobId,
) -> Result<Value, CommandError> {
    generation_service
        .cancel_job(job_id)
        .map(public_job_state_json)
        .map_err(CommandError::from)
}

fn public_job_state_json(state: JobState) -> Value {
    if state.kind == GenerationJobKind::Music {
        return serde_json::to_value(state).expect("music JobState is serializable");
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
    json!({
        "jobId": state.job_id,
        "context": null,
        "kind": "sfx",
        "status": state.status,
        "progress": state.progress,
        "stage": stage,
        "result": result,
        "error": error,
    })
}

fn list_sfx_review_batches_response(
    service: &SfxCandidateReviewService,
) -> Result<Vec<SfxReviewBatchProjectionV1>, CommandError> {
    service.list_batches().map_err(CommandError::from)
}

fn get_sfx_review_batch_response(
    service: &SfxCandidateReviewService,
    request_id: &str,
) -> Result<SfxReviewBatchProjectionV1, CommandError> {
    service.get_batch(request_id).map_err(CommandError::from)
}

fn sync_sfx_review_batch_response(
    service: &SfxCandidateReviewService,
    request_id: &str,
) -> Result<SfxReviewBatchProjectionV1, CommandError> {
    service.sync_batch(request_id).map_err(CommandError::from)
}

fn get_sfx_blind_review_package_response(
    service: &SfxCandidateReviewService,
    request_id: &str,
) -> Result<SfxBlindReviewPackageV1, CommandError> {
    service
        .get_blind_package(request_id)
        .map_err(CommandError::from)
}

fn get_sfx_review_audio_response(
    service: &SfxCandidateReviewService,
    package_sha256: &str,
    token: &str,
) -> Result<SfxReviewAudioPayloadV1, CommandError> {
    service
        .read_audio(package_sha256, token)
        .map_err(CommandError::from)
}

fn submit_sfx_human_review_response(
    service: &SfxCandidateReviewService,
    submission: SfxHumanReviewSubmissionV1,
) -> Result<SfxReviewBatchProjectionV1, CommandError> {
    service
        .submit_human_review(submission)
        .map_err(CommandError::from)
}

fn require_sfx_postproduction_service(
    state: &AppState,
) -> Result<&SfxPostproductionService, CommandError> {
    state.sfx_postproduction_service().ok_or_else(|| {
        CommandError::generic(
            "SFX_POSTPRODUCTION_UNAVAILABLE",
            "offline SFX post-production is not configured for this runtime",
        )
    })
}

fn get_sfx_postproduction_response(
    service: &SfxPostproductionService,
) -> Result<SfxPostproductionProjectionV1, CommandError> {
    service.get_projection().map_err(CommandError::from)
}

fn get_sfx_mastering_variant_audio_response(
    service: &SfxPostproductionService,
    variant_id: &str,
) -> Result<SfxReviewAudioPayloadV1, CommandError> {
    service
        .read_mastering_variant_audio(variant_id)
        .map_err(CommandError::from)
}

fn derive_sfx_layer_request_response(
    service: &SfxPostproductionService,
    command: SfxLayerRequestCommandV1,
) -> Result<SfxLayerRequestPlanV1, CommandError> {
    service
        .derive_layer_request(command)
        .map_err(CommandError::from)
}

fn create_sfx_composition_response(
    service: &SfxPostproductionService,
    command: SfxCompositionCommandV1,
) -> Result<SfxCompositionRevisionV1, CommandError> {
    service
        .create_composition(command)
        .map_err(CommandError::from)
}

fn create_sfx_mastering_variant_response(
    service: &SfxPostproductionService,
    command: SfxMasteringVariantCommandV1,
) -> Result<SfxMasteringVariantV1, CommandError> {
    service
        .create_mastering_variant(command)
        .map_err(CommandError::from)
}

fn build_sfx_mastering_comparison_set_response(
    service: &SfxPostproductionService,
    variant_ids: Vec<String>,
) -> Result<SfxMasteringComparisonSetV1, CommandError> {
    service
        .build_mastering_comparison_set(variant_ids)
        .map_err(CommandError::from)
}

fn submit_sfx_human_promotion_response(
    service: &SfxPostproductionService,
    submission: SfxHumanPromotionSubmissionV1,
) -> Result<SfxHumanPromotionRevisionV1, CommandError> {
    service
        .submit_human_promotion(submission)
        .map_err(CommandError::from)
}

fn get_waveform_peaks_response(
    generation_service: &GenerationService,
    waveform_service: &WaveformService,
    job_id: &JobId,
    buckets: u32,
) -> Result<Vec<f32>, CommandError> {
    let state = generation_service
        .get_job(job_id)
        .map_err(CommandError::from)?;
    if state.kind == GenerationJobKind::Sfx {
        return Err(CommandError::generic(
            "SFX_REVIEW_TOKEN_REQUIRED",
            "SFX candidate waveforms are available only through the blind review package token",
        ));
    }
    if state.status != JobStatus::Succeeded {
        return Err(CommandError::from(WaveformError::JobNotReady));
    }
    let result = state
        .result
        .ok_or_else(|| CommandError::from(WaveformError::ResultMissing))?;
    waveform_service
        .get_peaks(&result.wav_path, buckets)
        .map_err(CommandError::from)
}

pub mod commands {
    use serde_json::Value;
    use timbre_application::{
        AiProvider, JobId, ModelRuntimeOverview, SfxBlindReviewPackageV1, SfxCompositionCommandV1,
        SfxCompositionRevisionV1, SfxHumanPromotionRevisionV1, SfxHumanPromotionSubmissionV1,
        SfxHumanReviewSubmissionV1, SfxLayerRequestCommandV1, SfxLayerRequestPlanV1,
        SfxMasteringComparisonSetV1, SfxMasteringVariantCommandV1, SfxMasteringVariantV1,
        SfxPostproductionProjectionV1, SfxReviewAudioPayloadV1, SfxReviewBatchProjectionV1,
        SystemInteractionProductionRegistryRevisionProposalV1,
    };

    use super::{
        AiProviderDto, AppInfoDto, AppState, CommandError, ExpertMusicSubmissionV2Dto,
        MusicArrangementCandidateProjectionV2Dto, MusicArrangementPreviewV2Dto,
        MusicGenerationRequestV2Dto, MusicGenerationSubmissionV2Dto, MusicRouteOverviewDto,
        MusicSubmissionV2Dto, SfxProductionBatchReceiptV1Dto, SfxProductionRequestV1Dto,
        SfxProductionRouteOverviewV1Dto, SfxStageAPreparationV1Dto,
        SystemInteractionCandidateDevelopmentOverviewV1Dto,
        SystemInteractionCandidateHumanReviewV1Dto, SystemInteractionCandidatePrepareRequestV1Dto,
        SystemInteractionCandidateReviewPackManifestV1Dto,
        SystemInteractionProductionRevisionProposalRequestV1Dto,
        SystemInteractionReviewedCandidateAssetReceiptV1Dto,
        SystemInteractionTemplateAssetReceiptV1Dto, SystemInteractionTemplateRequestV1Dto,
        SystemInteractionTemplateResolutionV1Dto, add_ai_provider_response, app_info_response,
        build_sfx_mastering_comparison_set_response,
        build_system_interaction_production_registry_revision_proposal_response,
        cancel_job_response, create_sfx_composition_response,
        create_sfx_mastering_variant_response, derive_sfx_layer_request_response, get_job_response,
        get_model_runtime_overview_response, get_music_route_overview_response,
        get_project_overview_response, get_sfx_blind_review_package_response,
        get_sfx_mastering_variant_audio_response, get_sfx_postproduction_response,
        get_sfx_production_route_overview_response, get_sfx_review_audio_response,
        get_sfx_review_batch_response, get_sfx_stage_a_preparation_response,
        get_system_interaction_candidate_development_overview_response,
        get_system_interaction_candidate_review_audio_response, get_waveform_peaks_response,
        list_ai_providers_response, list_jobs_response, list_music_candidates_v2_response,
        list_sfx_review_batches_response, prepare_system_interaction_candidate_review_response,
        preview_music_arrangement_v2_response, remove_ai_provider_response,
        render_system_interaction_template_audio_response, require_sfx_postproduction_service,
        require_system_interaction_candidate_development_service,
        require_system_interaction_production_revision_service,
        require_system_interaction_template_asset_service,
        resolve_system_interaction_template_response,
        save_system_interaction_template_asset_response, set_default_ai_provider_response,
        submit_expert_music_v2_response, submit_music_v2_response,
        submit_sfx_human_promotion_response, submit_sfx_human_review_response,
        submit_sfx_production_response, submit_system_interaction_candidate_human_review_response,
        sync_sfx_review_batch_response, test_prompt_provider_response, update_ai_provider_response,
    };

    #[tauri::command]
    pub fn get_app_info(state: tauri::State<'_, AppState>) -> Result<AppInfoDto, CommandError> {
        app_info_response(state.app_service())
    }

    #[tauri::command]
    pub fn get_model_runtime_overview(
        state: tauri::State<'_, AppState>,
    ) -> Result<ModelRuntimeOverview, CommandError> {
        get_model_runtime_overview_response(state.model_runtime())
    }

    #[tauri::command]
    pub fn get_music_route_overview(state: tauri::State<'_, AppState>) -> MusicRouteOverviewDto {
        get_music_route_overview_response(state.music_route_overview())
    }

    #[tauri::command]
    pub fn list_ai_providers(
        state: tauri::State<'_, AppState>,
    ) -> Result<Vec<AiProviderDto>, CommandError> {
        list_ai_providers_response(state.ai_provider_service())
    }

    #[tauri::command]
    pub fn add_ai_provider(
        provider: AiProvider,
        state: tauri::State<'_, AppState>,
    ) -> Result<AiProviderDto, CommandError> {
        add_ai_provider_response(state.ai_provider_service(), provider)
    }

    #[tauri::command]
    pub fn update_ai_provider(
        provider: AiProvider,
        state: tauri::State<'_, AppState>,
    ) -> Result<AiProviderDto, CommandError> {
        update_ai_provider_response(state.ai_provider_service(), provider)
    }

    #[tauri::command]
    pub fn remove_ai_provider(
        id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<(), CommandError> {
        remove_ai_provider_response(state.ai_provider_service(), &id)
    }

    #[tauri::command]
    pub fn set_default_ai_provider(
        id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<AiProviderDto, CommandError> {
        set_default_ai_provider_response(state.ai_provider_service(), &id)
    }

    #[tauri::command]
    pub async fn test_prompt_provider(
        id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<(), CommandError> {
        let providers = state.ai_provider_service().clone();
        let expert = state.expert_generation_service().clone();
        tauri::async_runtime::spawn_blocking(move || {
            test_prompt_provider_response(&providers, &expert, &id)
        })
        .await
        .map_err(background_task_error)?
    }

    #[tauri::command]
    pub fn preview_music_arrangement_v2(
        request: MusicGenerationRequestV2Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<MusicArrangementPreviewV2Dto, CommandError> {
        preview_music_arrangement_v2_response(state.music_generation_entry_service(), request)
    }

    #[tauri::command]
    pub fn submit_music_v2(
        submission: MusicSubmissionV2Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<MusicGenerationSubmissionV2Dto, CommandError> {
        submit_music_v2_response(state.music_generation_entry_service(), submission)
    }

    #[tauri::command]
    pub async fn submit_expert_music_v2(
        submission: ExpertMusicSubmissionV2Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<MusicGenerationSubmissionV2Dto, CommandError> {
        let entry = state.music_generation_entry_service().clone();
        tauri::async_runtime::spawn_blocking(move || {
            submit_expert_music_v2_response(&entry, submission)
        })
        .await
        .map_err(background_task_error)?
    }

    #[tauri::command]
    pub fn list_music_candidates_v2(
        state: tauri::State<'_, AppState>,
    ) -> Result<Vec<MusicArrangementCandidateProjectionV2Dto>, CommandError> {
        list_music_candidates_v2_response(state.music_generation_entry_service())
    }

    #[tauri::command]
    pub fn submit_sfx_production(
        request: SfxProductionRequestV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxProductionBatchReceiptV1Dto, CommandError> {
        submit_sfx_production_response(state.sfx_production_entry_service(), request)
    }

    #[tauri::command]
    pub fn get_sfx_production_route_overview(
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxProductionRouteOverviewV1Dto, CommandError> {
        get_sfx_production_route_overview_response(state.sfx_production_entry_service())
    }

    #[tauri::command]
    pub fn get_sfx_stage_a_preparation() -> Result<SfxStageAPreparationV1Dto, CommandError> {
        get_sfx_stage_a_preparation_response()
    }

    #[tauri::command]
    pub fn resolve_system_interaction_template(
        request: SystemInteractionTemplateRequestV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<SystemInteractionTemplateResolutionV1Dto, CommandError> {
        resolve_system_interaction_template_response(
            state.system_interaction_template_service(),
            request,
        )
    }

    #[tauri::command]
    pub fn render_system_interaction_template_audio(
        request: SystemInteractionTemplateRequestV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<tauri::ipc::Response, CommandError> {
        render_system_interaction_template_audio_response(
            state.system_interaction_template_service(),
            request,
        )
    }

    #[tauri::command]
    pub fn save_system_interaction_template_asset(
        request: SystemInteractionTemplateRequestV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<SystemInteractionTemplateAssetReceiptV1Dto, CommandError> {
        save_system_interaction_template_asset_response(
            require_system_interaction_template_asset_service(&state)?,
            request,
        )
    }

    #[tauri::command]
    pub fn get_system_interaction_candidate_development_overview(
        state: tauri::State<'_, AppState>,
    ) -> Result<SystemInteractionCandidateDevelopmentOverviewV1Dto, CommandError> {
        Ok(
            get_system_interaction_candidate_development_overview_response(
                require_system_interaction_candidate_development_service(&state)?,
            ),
        )
    }

    #[tauri::command]
    pub fn prepare_system_interaction_candidate_review(
        request: SystemInteractionCandidatePrepareRequestV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<SystemInteractionCandidateReviewPackManifestV1Dto, CommandError> {
        prepare_system_interaction_candidate_review_response(
            require_system_interaction_candidate_development_service(&state)?,
            request,
        )
    }

    #[tauri::command]
    pub fn get_system_interaction_candidate_review_audio(
        package_sha256: String,
        slot_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<tauri::ipc::Response, CommandError> {
        get_system_interaction_candidate_review_audio_response(
            require_system_interaction_candidate_development_service(&state)?,
            &package_sha256,
            &slot_id,
        )
    }

    #[tauri::command]
    pub fn submit_system_interaction_candidate_human_review(
        submission: SystemInteractionCandidateHumanReviewV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<SystemInteractionReviewedCandidateAssetReceiptV1Dto, CommandError> {
        submit_system_interaction_candidate_human_review_response(
            require_system_interaction_candidate_development_service(&state)?,
            submission,
        )
    }

    #[tauri::command]
    pub fn build_system_interaction_production_registry_revision_proposal(
        request: SystemInteractionProductionRevisionProposalRequestV1Dto,
        state: tauri::State<'_, AppState>,
    ) -> Result<SystemInteractionProductionRegistryRevisionProposalV1, CommandError> {
        build_system_interaction_production_registry_revision_proposal_response(
            require_system_interaction_production_revision_service(&state)?,
            request,
        )
    }

    #[tauri::command]
    pub fn get_job(
        job_id: JobId,
        state: tauri::State<'_, AppState>,
    ) -> Result<Value, CommandError> {
        get_job_response(state.generation_service(), &job_id)
    }

    #[tauri::command]
    pub fn list_jobs(state: tauri::State<'_, AppState>) -> Vec<Value> {
        list_jobs_response(state.generation_service())
    }

    #[tauri::command]
    pub fn get_project_overview(state: tauri::State<'_, AppState>) -> Value {
        get_project_overview_response(state.generation_service())
    }

    #[tauri::command]
    pub fn cancel_job(
        job_id: JobId,
        state: tauri::State<'_, AppState>,
    ) -> Result<Value, CommandError> {
        cancel_job_response(state.generation_service(), &job_id)
    }

    #[tauri::command]
    pub fn list_sfx_review_batches(
        state: tauri::State<'_, AppState>,
    ) -> Result<Vec<SfxReviewBatchProjectionV1>, CommandError> {
        list_sfx_review_batches_response(state.sfx_candidate_review_service())
    }

    #[tauri::command]
    pub fn get_sfx_review_batch(
        request_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxReviewBatchProjectionV1, CommandError> {
        get_sfx_review_batch_response(state.sfx_candidate_review_service(), &request_id)
    }

    #[tauri::command]
    pub async fn sync_sfx_review_batch(
        request_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxReviewBatchProjectionV1, CommandError> {
        let service = state.sfx_candidate_review_service().clone();
        tauri::async_runtime::spawn_blocking(move || {
            sync_sfx_review_batch_response(&service, &request_id)
        })
        .await
        .map_err(sfx_review_background_task_error)?
    }

    #[tauri::command]
    pub fn get_sfx_blind_review_package(
        request_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxBlindReviewPackageV1, CommandError> {
        get_sfx_blind_review_package_response(state.sfx_candidate_review_service(), &request_id)
    }

    #[tauri::command]
    pub async fn get_sfx_review_audio(
        package_sha256: String,
        token: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxReviewAudioPayloadV1, CommandError> {
        let service = state.sfx_candidate_review_service().clone();
        tauri::async_runtime::spawn_blocking(move || {
            get_sfx_review_audio_response(&service, &package_sha256, &token)
        })
        .await
        .map_err(sfx_review_background_task_error)?
    }

    #[tauri::command]
    pub async fn submit_sfx_human_review(
        submission: SfxHumanReviewSubmissionV1,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxReviewBatchProjectionV1, CommandError> {
        let service = state.sfx_candidate_review_service().clone();
        tauri::async_runtime::spawn_blocking(move || {
            submit_sfx_human_review_response(&service, submission)
        })
        .await
        .map_err(sfx_review_background_task_error)?
    }

    #[tauri::command]
    pub fn get_sfx_postproduction(
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxPostproductionProjectionV1, CommandError> {
        get_sfx_postproduction_response(require_sfx_postproduction_service(&state)?)
    }

    #[tauri::command]
    pub fn get_sfx_mastering_variant_audio(
        variant_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxReviewAudioPayloadV1, CommandError> {
        get_sfx_mastering_variant_audio_response(
            require_sfx_postproduction_service(&state)?,
            &variant_id,
        )
    }

    #[tauri::command]
    pub async fn derive_sfx_layer_request(
        command: SfxLayerRequestCommandV1,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxLayerRequestPlanV1, CommandError> {
        let service = require_sfx_postproduction_service(&state)?.clone();
        tauri::async_runtime::spawn_blocking(move || {
            derive_sfx_layer_request_response(&service, command)
        })
        .await
        .map_err(sfx_postproduction_background_task_error)?
    }

    #[tauri::command]
    pub async fn create_sfx_composition(
        command: SfxCompositionCommandV1,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxCompositionRevisionV1, CommandError> {
        let service = require_sfx_postproduction_service(&state)?.clone();
        tauri::async_runtime::spawn_blocking(move || {
            create_sfx_composition_response(&service, command)
        })
        .await
        .map_err(sfx_postproduction_background_task_error)?
    }

    #[tauri::command]
    pub async fn create_sfx_mastering_variant(
        command: SfxMasteringVariantCommandV1,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxMasteringVariantV1, CommandError> {
        let service = require_sfx_postproduction_service(&state)?.clone();
        tauri::async_runtime::spawn_blocking(move || {
            create_sfx_mastering_variant_response(&service, command)
        })
        .await
        .map_err(sfx_postproduction_background_task_error)?
    }

    #[tauri::command]
    pub fn build_sfx_mastering_comparison_set(
        variant_ids: Vec<String>,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxMasteringComparisonSetV1, CommandError> {
        build_sfx_mastering_comparison_set_response(
            require_sfx_postproduction_service(&state)?,
            variant_ids,
        )
    }

    #[tauri::command]
    pub async fn submit_sfx_human_promotion(
        submission: SfxHumanPromotionSubmissionV1,
        state: tauri::State<'_, AppState>,
    ) -> Result<SfxHumanPromotionRevisionV1, CommandError> {
        let service = require_sfx_postproduction_service(&state)?.clone();
        tauri::async_runtime::spawn_blocking(move || {
            submit_sfx_human_promotion_response(&service, submission)
        })
        .await
        .map_err(sfx_postproduction_background_task_error)?
    }

    #[tauri::command]
    pub fn get_waveform_peaks(
        job_id: JobId,
        buckets: u32,
        state: tauri::State<'_, AppState>,
    ) -> Result<Vec<f32>, CommandError> {
        get_waveform_peaks_response(
            state.generation_service(),
            state.waveform_service(),
            &job_id,
            buckets,
        )
    }

    fn background_task_error(error: impl std::fmt::Display) -> CommandError {
        CommandError::generic(
            "PROMPT_WRITER_BACKGROUND_TASK_FAILED",
            format!("prompt writer background task failed: {error}"),
        )
    }

    fn sfx_review_background_task_error(error: impl std::fmt::Display) -> CommandError {
        CommandError::generic(
            "SFX_REVIEW_BACKGROUND_TASK_FAILED",
            format!("SFX review background task failed: {error}"),
        )
    }

    fn sfx_postproduction_background_task_error(error: impl std::fmt::Display) -> CommandError {
        CommandError::generic(
            "SFX_POSTPRODUCTION_BACKGROUND_TASK_FAILED",
            format!("SFX post-production background task failed: {error}"),
        )
    }
}

/// Exposes the canonical sample rate without leaking infrastructure details.
#[must_use]
pub const fn project_sample_rate_hz() -> u32 {
    timbre_application::project_sample_rate_hz()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        AiProviderDto, AppInfoDto, CommandError, ExpertMusicSubmissionV2Dto,
        MusicGenerationRequestV2Dto, MusicRouteOverviewEntryDto, MusicSubmissionV2Dto,
        SfxProductionRequestV1Dto, SystemInteractionCandidateDevelopmentOverviewV1Dto,
        SystemInteractionCandidateHumanReviewV1Dto, SystemInteractionCandidatePrepareRequestV1Dto,
        SystemInteractionProductionRevisionProposalRequestV1Dto,
        SystemInteractionReviewedCandidateAssetReceiptV1Dto,
        SystemInteractionTemplateAssetReceiptV1Dto, SystemInteractionTemplateRequestV1Dto,
        app_info_response, get_model_runtime_overview_response, get_music_route_overview_response,
        get_sfx_stage_a_preparation_response, render_system_interaction_template_audio_response,
        resolve_system_interaction_template_response, test_prompt_provider_response,
    };
    use serde_json::json;
    use tauri::ipc::{InvokeResponseBody, IpcResponse};
    use timbre_application::{
        AdvancedControls, AiError, AiProvider, AiProviderError, AiProviderService,
        AiProviderStorePort, AppService, ArrangementRole, ExpertGenerationService, GenerationError,
        KeyMode, KeySignature, ModelPackRuntimeState, ModelPackRuntimeStatus,
        ModelRuntimeCapability, ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode,
        ModelRuntimeOverview, ModelRuntimePort, MusicArrangementError, MusicGenerationRequestV2,
        MusicRouteOverviewPort, PromptWriterPort, QualityPolicy, RenderScope, RenderTarget,
        SfxPostproductionError, SfxPostproductionErrorCode,
        SystemInteractionCandidateDevelopmentOverviewV1, SystemInteractionEventId,
        SystemInteractionProductionBindingKind, SystemInteractionReviewedCandidateAssetReceiptV1,
        SystemInteractionTemplateAssetReceiptV1, SystemInteractionTemplateService, TimeSignature,
        Tonic, UnavailableMusicRouteOverview, VocalDelivery, VocalForegroundPriority,
        VocalPerformance, VocalPresence,
    };
    struct ReadyModelRuntime;

    #[derive(Debug, Default)]
    struct EmptyAiProviderStore;

    impl AiProviderStorePort for EmptyAiProviderStore {
        fn load(&self) -> Result<Vec<AiProvider>, AiProviderError> {
            Ok(Vec::new())
        }

        fn save(&self, _providers: &[AiProvider]) -> Result<(), AiProviderError> {
            Ok(())
        }
    }

    #[derive(Debug)]
    struct UnusedPromptWriter;

    impl PromptWriterPort for UnusedPromptWriter {
        fn write_prompt(
            &self,
            _provider: &AiProvider,
            _system: &str,
            _user: &str,
        ) -> Result<String, AiError> {
            panic!("AI client must not run without a configured provider")
        }
    }

    impl ModelRuntimePort for ReadyModelRuntime {
        fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
            Ok(ModelRuntimeOverview {
                mode: ModelRuntimeMode::Portable,
                model_pack_directory: "C:/test/modelpacks".to_owned(),
                music_ready: true,
                sound_effects_ready: false,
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
                        status: ModelPackRuntimeStatus::Missing,
                        version: None,
                        expected_directory: "C:/test/modelpacks/stable-audio-3-small-sfx"
                            .to_owned(),
                        detail: Some("install the SFX ModelPack".to_owned()),
                    },
                ],
            })
        }
    }

    #[test]
    fn get_app_info_contract_uses_camel_case_fields() {
        let response = app_info_response(&AppService::new()).expect("valid command response");
        let value = serde_json::to_value(response).expect("serializable command response");

        assert_eq!(
            value,
            json!({
                "name": "Timbre",
                "version": "0.2.0",
                "sampleRateHz": 48_000
            })
        );
    }

    #[test]
    fn sfx_postproduction_errors_keep_the_stable_ipc_code() {
        let value = serde_json::to_value(CommandError::from(SfxPostproductionError {
            code: SfxPostproductionErrorCode::Tamper,
            field: "artifact",
            message: "hash mismatch".to_owned(),
        }))
        .expect("serialize post-production error");
        assert_eq!(value["code"], "SFX_POSTPRODUCTION_TAMPER");
        assert_eq!(value["message"], "artifact: hash mismatch");
        assert!(value.get("relativePath").is_none());
        assert!(value.get("modelPath").is_none());
    }

    #[test]
    fn app_info_dto_is_type_safe() {
        let response = app_info_response(&AppService::new()).expect("valid command response");

        assert_eq!(
            response,
            AppInfoDto {
                name: "Timbre".to_owned(),
                version: "0.2.0".to_owned(),
                sample_rate_hz: 48_000,
            }
        );
    }

    #[test]
    fn model_runtime_overview_contract_uses_camel_case_fields() {
        let response = get_model_runtime_overview_response(&ReadyModelRuntime)
            .expect("valid model runtime response");
        let value = serde_json::to_value(response).expect("serializable model runtime response");

        assert_eq!(value["mode"], "portable");
        assert_eq!(value["modelPackDirectory"], "C:/test/modelpacks");
        assert_eq!(value["musicReady"], true);
        assert_eq!(value["soundEffectsReady"], false);
        assert_eq!(value["packs"][1]["status"], "missing");
        assert!(value.get("model_pack_directory").is_none());
    }

    #[test]
    fn route_overview_is_a_camel_case_read_only_current_blocked_matrix() {
        let response = get_music_route_overview_response(&UnavailableMusicRouteOverview);
        let value = serde_json::to_value(response).expect("serializable route overview");

        assert_eq!(value["schemaVersion"], "1.0.0");
        assert_eq!(
            value["genericAceSingleMixSubstrate"]["visibility"],
            "internal_only"
        );
        let public = value["publicExpertCandidateProfiles"]
            .as_array()
            .expect("seven public route projections");
        assert_eq!(public.len(), 7);
        assert!(public.iter().all(|entry| {
            entry["status"] == "blocked"
                && entry["lmThinking"] == true
                && entry["visibility"] == "public"
        }));
        assert!(value.get("public_expert_candidate_profiles").is_none());
        assert!(
            public
                .iter()
                .all(|entry| entry.get("executionAdmission").is_none())
        );
        let vocal = &value["genericAceSingleMixSubstrate"]["vocalPerformance"];
        assert_eq!(
            vocal,
            &json!({
                "presence": "instrumental",
                "delivery": null,
                "foregroundPriority": "none",
            })
        );
        assert!(vocal.get("foreground_priority").is_none());
    }

    #[test]
    fn route_overview_nested_wire_projection_freezes_camel_case_future_fields() {
        let mut entry = UnavailableMusicRouteOverview
            .get_music_route_overview()
            .generic_ace_single_mix_substrate;
        entry.render_target = Some(RenderTarget {
            section_id: "chorus_1".to_owned(),
            role: Some(ArrangementRole::Harmony),
        });
        entry.vocal_performance = VocalPerformance {
            presence: VocalPresence::LeadVocal,
            delivery: Some(VocalDelivery::Clear),
            foreground_priority: VocalForegroundPriority::High,
        };
        entry.advanced_controls = Some(AdvancedControls {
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
        let value = serde_json::to_value(MusicRouteOverviewEntryDto::from(entry))
            .expect("explicit route overview DTO");

        assert_eq!(
            value["renderTarget"],
            json!({ "sectionId": "chorus_1", "role": "harmony" })
        );
        assert_eq!(
            value["vocalPerformance"],
            json!({ "presence": "lead_vocal", "delivery": "clear", "foregroundPriority": "high" })
        );
        assert_eq!(
            value["advancedControls"],
            json!({
                "steps": 64,
                "guidanceMilli": 8_000,
                "bpm": 112,
                "keySignature": { "tonic": "D", "mode": "minor" },
                "timeSignature": { "numerator": 4, "denominator": 4 },
                "lmThinking": true,
            })
        );
        for snake_case in [
            "section_id",
            "foreground_priority",
            "guidance_milli",
            "key_signature",
            "time_signature",
        ] {
            assert!(
                !serde_json::to_string(&value)
                    .expect("wire JSON")
                    .contains(snake_case),
                "route overview must not leak {snake_case}"
            );
        }
    }

    #[test]
    fn model_runtime_error_wrappers_serialize_machine_readable_admission_context() {
        let model_runtime_error = ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackNotInstalled,
            "acestep-1.5-music",
            ModelRuntimeCapability::Music,
            "unpack the music ModelPack into the configured directory",
        );
        let values = [
            serde_json::to_value(CommandError::from(model_runtime_error.clone()))
                .expect("serialize direct ModelRuntimeError"),
            serde_json::to_value(CommandError::from(GenerationError::ModelRuntime(
                model_runtime_error.clone(),
            )))
            .expect("serialize GenerationError ModelRuntime wrapper"),
            serde_json::to_value(CommandError::from(
                timbre_application::MusicGenerationEntryError::ModelRuntime(model_runtime_error),
            ))
            .expect("serialize entry facade ModelRuntime wrapper"),
        ];

        for value in values {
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
        }

        let generic = serde_json::to_value(CommandError::from(GenerationError::InvalidParams {
            field: "prompt",
            message: "must not be empty".to_owned(),
        }))
        .expect("serialize non-ModelPack command error");
        assert!(generic.get("packId").is_none());
        assert!(generic.get("capability").is_none());
        assert!(generic.get("guidance").is_none());
    }

    #[test]
    fn sfx_production_wire_is_camel_case_strict_and_provider_neutral() {
        let value = json!({
            "schemaVersion":"1.0.0","requestId":"sfx-request-01","workflowId":null,"candidateCount":2,
            "intent":{"schemaVersion":"1.0.0","intentId":"sfx-intent-01","eventKey":"ui.enter","locale":"zh-CN","category":"ui","useCase":"one_shot",
            "design":{"source":"soft bell","action":"single rising confirmation","object":"game interface","materials":["warm bell"],"energyCharacter":null,"temporal":{"onset":"rounded","body":"two notes","tail":"short decay","targetMs":900,"loop":false},"perspective":"close centered","space":"dry","desiredTimbre":["warm"],"recognitionCues":["rising pair"]},
            "constraints":{"forbiddenArtifacts":["speech"],"speech":"forbidden","music":"forbidden"},"layerRoles":["transient","body"],"masteringProfile":"ui_tonal_soft","humanReviewRequired":true}
        });
        let dto: SfxProductionRequestV1Dto =
            serde_json::from_value(value.clone()).expect("strict SFX wire");
        let request: timbre_application::SfxProductionRequestV1 = dto.into();
        request.validate().expect("application request");
        for key in [
            "prompt",
            "negative",
            "seed",
            "steps",
            "cfg",
            "providerId",
            "modelPath",
        ] {
            let mut tampered = value.clone();
            tampered[key] = json!(1);
            assert!(
                serde_json::from_value::<SfxProductionRequestV1Dto>(tampered).is_err(),
                "{key}"
            );
        }
        let mut missing_nullable = value.clone();
        missing_nullable
            .as_object_mut()
            .expect("request object")
            .remove("workflowId");
        assert!(serde_json::from_value::<SfxProductionRequestV1Dto>(missing_nullable).is_err());

        for changed in [
            {
                let mut changed = value.clone();
                changed["candidateCount"] = json!(null);
                changed
            },
            {
                let mut changed = value.clone();
                changed["intent"]["category"] = json!("UI");
                changed
            },
            {
                let mut changed = value.clone();
                changed["intent"]["useCase"] = json!("One_Shot");
                changed
            },
            {
                let mut changed = value.clone();
                changed["intent"]["design"]["futureField"] = json!(true);
                changed
            },
            {
                let mut changed = value.clone();
                changed["intent"]["design"]["temporal"]["targetMs"] = json!(null);
                changed
            },
        ] {
            assert!(
                serde_json::from_value::<SfxProductionRequestV1Dto>(changed).is_err(),
                "missing/null/casing/nested future mutation crossed IPC"
            );
        }
    }

    #[test]
    fn stage_a_preparation_ipc_is_exact_read_only_and_private_control_free() {
        let response = get_sfx_stage_a_preparation_response().expect("Stage A preparation");
        let value = serde_json::to_value(response).expect("serialize preparation");
        assert_eq!(value["schemaVersion"], "1.0.0");
        assert_eq!(value["expectedTrialCount"], 48);
        assert_eq!(value["strategyCount"], 2);
        assert_eq!(value["seedCount"], 3);
        assert_eq!(value["categories"].as_array().expect("categories").len(), 4);
        assert_eq!(value["realRunAuthorized"], false);
        assert_eq!(value["qualificationGranted"], false);
        let encoded = value.to_string().to_ascii_lowercase();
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
    }

    #[test]
    fn prompt_provider_test_reports_provider_not_configured_before_network() {
        let providers = AiProviderService::new(Arc::new(EmptyAiProviderStore));
        let expert = ExpertGenerationService::new(Arc::new(UnusedPromptWriter));

        let error = test_prompt_provider_response(&providers, &expert, "missing")
            .expect_err("missing provider must return a command error");

        assert_eq!(error.code, "AI_PROVIDER_NOT_CONFIGURED");
        assert!(!error.message.is_empty());
    }

    #[test]
    fn provider_dto_never_serializes_api_key() {
        let dto = AiProviderDto::from(AiProvider {
            id: "provider-1".to_owned(),
            name: "Prompt Service".to_owned(),
            provider_type: timbre_application::AiProviderType::OpenAiCompatible,
            api_key: "must-not-leak".to_owned(),
            base_url: "https://example.invalid/v1".to_owned(),
            model: "prompt-model".to_owned(),
            is_default: true,
        });
        let value = serde_json::to_value(dto).expect("serialize provider metadata");

        assert_eq!(value["hasApiKey"], true);
        assert!(value.get("apiKey").is_none());
        assert!(!value.to_string().contains("must-not-leak"));
    }

    #[test]
    fn music_v2_wire_requires_explicit_nullable_fields_and_rejects_legacy_controls() {
        let canonical = music_v2_request_json();
        let dto: MusicGenerationRequestV2Dto =
            serde_json::from_value(canonical.clone()).expect("strict camelCase v2 request");
        let request = MusicGenerationRequestV2::try_from(dto).expect("map v2 request");
        assert_eq!(request.request_id, "music-request-v2-0123456789abcdef");
        assert_eq!(request.lyrics, None);
        assert_eq!(request.render_scope, RenderScope::FullSong);

        let mut missing_nullable = canonical.clone();
        missing_nullable
            .as_object_mut()
            .expect("request object")
            .remove("lyrics");
        assert!(
            serde_json::from_value::<MusicGenerationRequestV2Dto>(missing_nullable).is_err(),
            "nullable lyrics must be present as null, never silently defaulted"
        );

        let mut legacy = canonical;
        legacy["seed"] = json!(1);
        assert!(
            serde_json::from_value::<MusicGenerationRequestV2Dto>(legacy).is_err(),
            "legacy engine controls must not cross the IPC v2 boundary"
        );

        for private_or_authority_field in [
            "executionAdmission",
            "routeAssessment",
            "ready",
            "dependencyFingerprintSha256",
            "referenceSnapshot",
            "modelRoot",
            "authority",
        ] {
            let mut injected = music_v2_request_json();
            injected.as_object_mut().expect("request object").insert(
                private_or_authority_field.to_owned(),
                json!("caller-controlled"),
            );
            assert!(
                serde_json::from_value::<MusicGenerationRequestV2Dto>(injected).is_err(),
                "{private_or_authority_field} must not cross the IPC v2 request boundary"
            );
        }

        assert!(
            serde_json::from_value::<MusicSubmissionV2Dto>(json!({
                "request": music_v2_request_json(),
                "executionAdmission": { "ready": true }
            }))
            .is_err(),
            "the submission wrapper must not accept a caller-provided private admission"
        );
    }

    #[test]
    fn music_v2_submission_context_is_optional_as_a_whole_but_strict_when_present() {
        let request = music_v2_request_json();
        serde_json::from_value::<MusicSubmissionV2Dto>(json!({ "request": request }))
            .expect("desktop no-delivery submission permits omitted context");
        serde_json::from_value::<ExpertMusicSubmissionV2Dto>(json!({
            "request": music_v2_request_json(),
            "providerId": null,
            "context": { "workflowId": null, "delivery": null }
        }))
        .expect("expert context requires explicit nullable inner fields");
        assert!(
            serde_json::from_value::<MusicSubmissionV2Dto>(json!({
                "request": music_v2_request_json(),
                "context": { "workflowId": null }
            }))
            .is_err(),
            "a context cannot be partially default-upgraded"
        );
        assert!(
            serde_json::from_value::<ExpertMusicSubmissionV2Dto>(json!({
                "request": music_v2_request_json(),
                "resolvedPromptProviderId": "writer-a"
            }))
            .is_err(),
            "callers must not inject the private resolved Prompt Writer provenance"
        );
    }

    #[test]
    fn route_errors_preserve_typed_camel_case_admission_context() {
        let request = MusicGenerationRequestV2::try_from(
            serde_json::from_value::<MusicGenerationRequestV2Dto>(music_v2_request_json())
                .expect("valid camelCase request"),
        )
        .expect("map valid request");
        let error = MusicArrangementError::route_unavailable(
            &request,
            "ace_single_mix_candidate_v1",
            "test route closure",
        );
        let value =
            serde_json::to_value(CommandError::from(error)).expect("serialize typed route error");
        assert_eq!(value["code"], "ARRANGEMENT_ROUTE_UNAVAILABLE");
        assert_eq!(value["profileId"], "rock-balanced-v1");
        assert_eq!(value["route"], "ace_single_mix_candidate_v1");
        assert_eq!(value["qualityPolicy"], "candidate_only");
        assert_eq!(value["renderScope"], "full_song");
        assert!(
            value["guidance"]
                .as_str()
                .is_some_and(|value| !value.is_empty())
        );
        assert_eq!(request.quality_policy, QualityPolicy::CandidateOnly);
    }

    #[test]
    fn system_interaction_template_wire_is_strict_and_raw_audio_is_pcm24_wav() {
        let service = SystemInteractionTemplateService::new();
        let standard = json!({
            "schemaVersion": "1.0.0",
            "requestId": "system-template-001",
            "mode": "standard",
            "standard": { "eventId": "confirm", "styleId": "crystal_tech--balanced" },
            "custom": null
        });
        let dto = serde_json::from_value::<SystemInteractionTemplateRequestV1Dto>(standard.clone())
            .expect("strict standard template DTO");
        let resolution = resolve_system_interaction_template_response(&service, dto)
            .expect("resolve standard template");
        assert_eq!(
            resolution.event_id,
            timbre_application::SystemInteractionEventId::Confirm
        );
        assert_eq!(resolution.style_id, "crystal_tech--balanced");
        assert_eq!(
            resolution.event_qualification_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_EVENT_QUALIFICATION_SHA256
        );
        assert_eq!(
            resolution.event_style_override_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_SHA256
        );
        assert_eq!(
            resolution.event_style_expansion_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_SHA256
        );
        assert_eq!(
            resolution.reviewed_anchor_expansion_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_SHA256
        );
        assert_eq!(
            resolution.cross_style_semantic_scope_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_SHA256
        );
        assert_eq!(
            resolution.sound_expression_authority_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_SHA256
        );
        assert_eq!(
            resolution.sonic_family_authority_payload_sha256,
            timbre_application::SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_SHA256
        );
        assert!(resolution.production_ready);
        assert!(!resolution.suite_style_standard_granted);
        assert!(!resolution.raw_dsp_controls_exposed);

        let response = render_system_interaction_template_audio_response(
            &service,
            serde_json::from_value(standard.clone()).expect("render DTO"),
        )
        .expect("raw audio response");
        match response.body().expect("IPC response body") {
            InvokeResponseBody::Raw(bytes) => {
                assert_eq!(&bytes[..4], b"RIFF");
                assert_eq!(&bytes[8..12], b"WAVE");
                assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 2);
                assert_eq!(
                    u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]),
                    48_000
                );
                assert_eq!(u16::from_le_bytes([bytes[34], bytes[35]]), 24);
            }
            InvokeResponseBody::Json(_) => panic!("audio command must return raw bytes"),
        }

        for changed in [
            {
                let mut value = standard.clone();
                value["future"] = json!(true);
                value
            },
            {
                let mut value = standard.clone();
                value["custom"] = json!({ "description": "确认", "locale": "zh-cn" });
                value
            },
            {
                let mut value = standard;
                value["standard"]["styleId"] = json!("crystal_tech--spacious");
                value
            },
        ] {
            let decoded = serde_json::from_value::<SystemInteractionTemplateRequestV1Dto>(changed);
            if let Ok(dto) = decoded {
                assert!(
                    resolve_system_interaction_template_response(&service, dto).is_err(),
                    "semantic mutation must fail in application validation"
                );
            }
        }

        let notification_neutral = json!({
            "schemaVersion": "1.0.0",
            "requestId": "notification-neutral-001",
            "mode": "standard",
            "standard": { "eventId": "notification", "styleId": "neutral_clear--balanced" },
            "custom": null
        });
        let notification_resolution = resolve_system_interaction_template_response(
            &service,
            serde_json::from_value(notification_neutral.clone()).expect("notification DTO"),
        )
        .expect("reviewed notification-neutral cell");
        assert_eq!(notification_resolution.style_id, "neutral_clear--balanced");
        let mut unreviewed = notification_neutral;
        unreviewed["standard"]["styleId"] = json!("soft_round--balanced");
        assert!(
            resolve_system_interaction_template_response(
                &service,
                serde_json::from_value(unreviewed).expect("unreviewed notification DTO"),
            )
            .is_err()
        );

        let select_neutral = json!({
            "schemaVersion": "1.0.0",
            "requestId": "select-neutral-001",
            "mode": "standard",
            "standard": { "eventId": "select", "styleId": "neutral_clear--balanced" },
            "custom": null
        });
        let select_resolution = resolve_system_interaction_template_response(
            &service,
            serde_json::from_value(select_neutral.clone()).expect("select DTO"),
        )
        .expect("Batch 39 reviewed select-neutral cell");
        assert_eq!(select_resolution.event_id, SystemInteractionEventId::Select);
        let mut select_unreviewed = select_neutral;
        select_unreviewed["standard"]["styleId"] = json!("soft_round--balanced");
        assert!(
            resolve_system_interaction_template_response(
                &service,
                serde_json::from_value(select_unreviewed).expect("unreviewed select DTO"),
            )
            .is_err()
        );

        let toggle_on = json!({
            "schemaVersion": "1.0.0",
            "requestId": "toggle-on-neutral-001",
            "mode": "standard",
            "standard": { "eventId": "toggle_on", "styleId": "neutral_clear--balanced" },
            "custom": null
        });
        assert!(
            resolve_system_interaction_template_response(
                &service,
                serde_json::from_value(toggle_on).expect("toggle-on DTO"),
            )
            .is_ok()
        );

        let reviewed_anchor = json!({
            "schemaVersion": "1.0.0",
            "requestId": "achievement-neutral-001",
            "mode": "standard",
            "standard": { "eventId": "achievement", "styleId": "neutral_clear--balanced" },
            "custom": null
        });
        assert!(
            resolve_system_interaction_template_response(
                &service,
                serde_json::from_value(reviewed_anchor).expect("reviewed anchor DTO"),
            )
            .is_ok()
        );

        let warning_neutral = json!({
            "schemaVersion": "1.0.0",
            "requestId": "warning-neutral-001",
            "mode": "standard",
            "standard": { "eventId": "warning", "styleId": "neutral_clear--balanced" },
            "custom": null
        });
        let warning_resolution = resolve_system_interaction_template_response(
            &service,
            serde_json::from_value(warning_neutral.clone()).expect("warning DTO"),
        )
        .expect("Batch 37 reviewed warning-neutral cell");
        assert_eq!(
            warning_resolution.event_id,
            SystemInteractionEventId::Warning
        );
        let mut warning_unreviewed = warning_neutral;
        warning_unreviewed["standard"]["styleId"] = json!("soft_round--balanced");
        assert!(
            resolve_system_interaction_template_response(
                &service,
                serde_json::from_value(warning_unreviewed).expect("unreviewed warning DTO"),
            )
            .is_err()
        );
    }

    #[test]
    fn system_interaction_project_asset_receipt_is_strict_and_path_free() {
        let dto = SystemInteractionTemplateAssetReceiptV1Dto::from(
            SystemInteractionTemplateAssetReceiptV1 {
                schema_version: "1.0.0".to_owned(),
                request_id: "select-neutral-asset-001".to_owned(),
                event_id: SystemInteractionEventId::Select,
                style_id: "neutral_clear--balanced".to_owned(),
                asset_id: "550e8400-e29b-51d4-a716-446655440000".to_owned(),
                media_sha256: "81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f"
                    .to_owned(),
                bytes: 20_000,
                frame_count: 3_000,
                sample_rate_hz: 48_000,
                channels: 2,
                sample_width_bits: 24,
                production_cell_registry_sha256:
                    "29a04b78160837ba25928993271d3589285ea983e4144f1d3e07cd57affb33a0".to_owned(),
                production_binding_kind:
                    SystemInteractionProductionBindingKind::LegacyExactHumanAudio,
                event_score_sha256: None,
                project_revision: 7,
                idempotent_replay: false,
            },
        );
        let value = serde_json::to_value(dto).expect("asset receipt JSON");
        assert_eq!(value["schemaVersion"], "1.0.0");
        assert_eq!(value["eventId"], "select");
        assert_eq!(value["projectRevision"], 7);
        assert_eq!(value["idempotentReplay"], false);
        assert_eq!(value["productionBindingKind"], "legacy_exact_human_audio");
        assert!(value["eventScoreSha256"].is_null());
        let object = value.as_object().expect("asset receipt object");
        for forbidden in [
            "path",
            "relativePath",
            "providerId",
            "modelId",
            "seed",
            "dspControls",
        ] {
            assert!(!object.contains_key(forbidden));
        }
        assert_eq!(object.len(), 16);
    }

    #[test]
    fn system_interaction_candidate_development_wire_is_strict_path_free_and_nonproduction() {
        let overview = SystemInteractionCandidateDevelopmentOverviewV1Dto::from(
            SystemInteractionCandidateDevelopmentOverviewV1 {
                available: true,
                renderer_source_sha256: "a".repeat(64),
                supported_render_functions: vec!["render_verified_state_lock".to_owned()],
                machine_preflight_required: true,
                human_review_required: true,
                automatic_production_qualification: false,
            },
        );
        let overview = serde_json::to_value(overview).expect("candidate overview JSON");
        assert_eq!(overview["machinePreflightRequired"], true);
        assert_eq!(overview["humanReviewRequired"], true);
        assert_eq!(overview["automaticProductionQualification"], false);

        let prepare = json!({
            "anchorScoreJson": "{}",
            "candidateScoreJson": "{}",
            "productionTarget": { "eventId": "confirm", "styleId": "crystal_tech--balanced" }
        });
        assert!(
            serde_json::from_value::<SystemInteractionCandidatePrepareRequestV1Dto>(
                prepare.clone()
            )
            .is_ok()
        );
        for changed in [
            json!({"candidateScoreJson": "{}"}),
            json!({"anchorScoreJson": null, "candidateScoreJson": "{}", "productionTarget": { "eventId": "confirm", "styleId": "crystal_tech--balanced" }}),
            json!({"anchorScoreJson": "{}", "candidateScoreJson": "{}", "productionTarget": { "eventId": "confirm", "styleId": "crystal_tech--balanced" }, "future": true}),
        ] {
            assert!(
                serde_json::from_value::<SystemInteractionCandidatePrepareRequestV1Dto>(changed)
                    .is_err()
            );
        }

        let human = json!({
            "contract": "timbre_system_interaction_candidate_human_review_v1",
            "reviewId": "review_01",
            "reviewerId": "human_reviewer",
            "packageId": "system_review_0123456789abcdef",
            "packageSha256": "a".repeat(64),
            "slotId": "candidate_01",
            "candidateScoreSha256": "b".repeat(64),
            "candidateWavSha256": "c".repeat(64),
            "preflightReceiptSha256": "d".repeat(64),
            "productionTarget": { "eventId": "confirm", "styleId": "crystal_tech--balanced" },
            "eventClarity": true,
            "causalCoherence": true,
            "comfort": true,
            "repetitionSuitable": true,
            "productionUsable": true,
            "themeCohesive": true,
            "qualityTier": "solid",
            "decisionConfidence": "high",
            "notes": "clear causal system interaction"
        });
        assert!(
            serde_json::from_value::<SystemInteractionCandidateHumanReviewV1Dto>(human.clone())
                .is_ok()
        );
        for mutate in ["missing", "null", "enum", "future"] {
            let mut changed = human.clone();
            match mutate {
                "missing" => {
                    changed.as_object_mut().unwrap().remove("packageSha256");
                }
                "null" => changed["candidateWavSha256"] = serde_json::Value::Null,
                "enum" => changed["qualityTier"] = json!("SOLID"),
                "future" => changed["future"] = json!(true),
                _ => unreachable!(),
            }
            assert!(
                serde_json::from_value::<SystemInteractionCandidateHumanReviewV1Dto>(changed)
                    .is_err()
            );
        }

        let proposal_request = json!({
            "reviewedAssetId": "550e8400-e29b-51d4-a716-446655440000",
            "productionTarget": { "eventId": "confirm", "styleId": "crystal_tech--balanced" },
            "expectedBaseRegistrySha256": "a".repeat(64)
        });
        assert!(
            serde_json::from_value::<SystemInteractionProductionRevisionProposalRequestV1Dto>(
                proposal_request.clone()
            )
            .is_ok()
        );
        for mutate in ["missing", "null", "enum", "nested_future", "future"] {
            let mut changed = proposal_request.clone();
            match mutate {
                "missing" => {
                    changed.as_object_mut().unwrap().remove("reviewedAssetId");
                }
                "null" => changed["expectedBaseRegistrySha256"] = serde_json::Value::Null,
                "enum" => changed["productionTarget"]["eventId"] = json!("CONFIRM"),
                "nested_future" => changed["productionTarget"]["future"] = json!(true),
                "future" => changed["future"] = json!(true),
                _ => unreachable!(),
            }
            assert!(
                serde_json::from_value::<SystemInteractionProductionRevisionProposalRequestV1Dto>(
                    changed
                )
                .is_err()
            );
        }

        let receipt = SystemInteractionReviewedCandidateAssetReceiptV1Dto::from(
            SystemInteractionReviewedCandidateAssetReceiptV1 {
                schema_version: "1.0.0".to_owned(),
                theme_id: "clean_digital".to_owned(),
                anchor_event_id: "data_sync_completed".to_owned(),
                candidate_event_id: "verified_state_lock".to_owned(),
                asset_id: "550e8400-e29b-51d4-a716-446655440000".to_owned(),
                media_sha256: "a".repeat(64),
                anchor_score_sha256: "1".repeat(64),
                candidate_score_sha256: "b".repeat(64),
                engine_source_sha256: "c".repeat(64),
                preflight_receipt_sha256: "d".repeat(64),
                review_pack_sha256: "e".repeat(64),
                human_review_sha256: "f".repeat(64),
                project_revision: 8,
                idempotent_replay: false,
                production_ready: false,
                production_registry_update_required: true,
            },
        );
        let receipt = serde_json::to_value(receipt).expect("reviewed candidate receipt JSON");
        assert_eq!(receipt["productionReady"], false);
        assert_eq!(receipt["productionRegistryUpdateRequired"], true);
        let object = receipt.as_object().expect("receipt object");
        for forbidden in [
            "path",
            "relativePath",
            "wavBytes",
            "providerId",
            "dspControls",
        ] {
            assert!(!object.contains_key(forbidden));
        }
    }

    fn music_v2_request_json() -> serde_json::Value {
        json!({
            "schemaVersion": "2.0.0",
            "requestId": "music-request-v2-0123456789abcdef",
            "projectId": "550e8400-e29b-41d4-a716-446655440000",
            "productMode": "expert",
            "styleProfileId": "rock-balanced-v1",
            "qualityPolicy": "candidate_only",
            "renderScope": "full_song",
            "renderTarget": null,
            "densityProfileId": "balanced-v1",
            "intentionalMinimalReason": null,
            "vocalPerformance": { "presence": "instrumental", "delivery": null, "foregroundPriority": "none" },
            "advancedControls": null,
            "arrangementContractVersion": "1.0.0",
            "durationFrames": 480000,
            "description": "strict IPC v2 request",
            "lyrics": null,
            "referenceUse": { "assetId": null, "scope": "none" },
            "parentCandidateSha256": null
        })
    }
}
