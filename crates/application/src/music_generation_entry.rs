//! Batch 2's sole application facade for music submission entry points.
//!
//! The facade deliberately owns ordering.  Desktop IPC and MCP may deserialize different
//! camelCase transport DTOs, but neither may compile a plan, build legacy engine parameters, or
//! invoke a dispatcher directly.

use std::{
    fmt::{self, Display},
    sync::Arc,
};

use serde::Serialize;
use timbre_domain::PROJECT_SAMPLE_RATE_HZ;

use crate::{
    AiProviderError, AiProviderService, ArrangementCompiler, CompiledArrangement,
    ExpertGenerationError, ExpertGenerationService, ModelRuntimeCapability, ModelRuntimeError,
    ModelRuntimePort, MusicArrangementCandidateProjectionV2, MusicArrangementError,
    MusicArrangementExecutionProjectionV1, MusicArrangementOrchestrationContextV1,
    MusicGenerationRequestV2, MusicQualityStatus, PrepareAndSubmitMusicGeneration, ProductMode,
    RenderScope, StyleProfileId, canonical_expert_draft_fingerprint, select_ai_provider,
    validate_execution_vocal_lyrics,
};

const MAX_ACE_DURATION_SECONDS: u64 = 600;

/// Error returned by the injected delivery-root admission authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicArrangementDeliveryAdmissionError {
    InvalidContext(String),
    RootNotRegistered(String),
}

impl MusicArrangementDeliveryAdmissionError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::InvalidContext(_) => "ARTIFACT_DELIVERY_INVALID",
            Self::RootNotRegistered(_) => "ARTIFACT_DELIVERY_ROOT_UNKNOWN",
        }
    }
}

impl fmt::Display for MusicArrangementDeliveryAdmissionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidContext(message) => formatter.write_str(message),
            Self::RootNotRegistered(root_id) => {
                write!(
                    formatter,
                    "artifact delivery root is not registered: {root_id}"
                )
            }
        }
    }
}

impl std::error::Error for MusicArrangementDeliveryAdmissionError {}

/// Read-only boundary to the same production delivery-root authority that later commits WAV
/// artifacts.  It never accepts a root merely because its identifier has a valid lexical form.
pub trait MusicArrangementDeliveryAdmissionPort: Send + Sync {
    fn admit(
        &self,
        context: Option<&MusicArrangementOrchestrationContextV1>,
    ) -> Result<(), MusicArrangementDeliveryAdmissionError>;
}

/// Desktop composition has no controller-managed delivery roots.  Context-free desktop music
/// submissions are allowed; any attempted delivery fails before persistence.
#[derive(Debug, Default)]
pub struct NoExternalMusicArrangementDeliveryAdmission;

impl MusicArrangementDeliveryAdmissionPort for NoExternalMusicArrangementDeliveryAdmission {
    fn admit(
        &self,
        context: Option<&MusicArrangementOrchestrationContextV1>,
    ) -> Result<(), MusicArrangementDeliveryAdmissionError> {
        if let Some(delivery) = context.and_then(MusicArrangementOrchestrationContextV1::delivery) {
            return Err(MusicArrangementDeliveryAdmissionError::RootNotRegistered(
                delivery.root_id().to_owned(),
            ));
        }
        Ok(())
    }
}

/// Safe local-only arrangement preview.  It is not an approval and does not state that a route
/// is executable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct MusicArrangementPreviewV2 {
    pub compiler_version: String,
    pub arrangement_plan_sha256: String,
    pub profile_id: StyleProfileId,
    pub render_scope: RenderScope,
    pub sections: Vec<MusicArrangementPreviewSectionV2>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct MusicArrangementPreviewSectionV2 {
    pub section_id: String,
    pub function: crate::SectionFunction,
    pub start_frame: u64,
    pub end_frame: u64,
    pub roles: crate::SectionRoles,
}

impl From<(&CompiledArrangement, &MusicGenerationRequestV2)> for MusicArrangementPreviewV2 {
    fn from((compiled, request): (&CompiledArrangement, &MusicGenerationRequestV2)) -> Self {
        Self {
            compiler_version: compiled.section_arrangement_plan.compiler_version.clone(),
            arrangement_plan_sha256: compiled.canonical_plan_sha256.clone(),
            profile_id: request.style_profile_id,
            render_scope: request.render_scope,
            sections: compiled
                .section_arrangement_plan
                .sections
                .iter()
                .map(|section| MusicArrangementPreviewSectionV2 {
                    section_id: section.section_id.clone(),
                    function: section.section_function,
                    start_frame: section.start_frame,
                    end_frame: section.end_frame,
                    roles: section.roles.clone(),
                })
                .collect(),
        }
    }
}

/// Accepted candidate submission returned to transports.  The `quality_status` will currently
/// remain `planned`; neither this value nor a downstream job success means final acceptance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct MusicGenerationSubmissionV2 {
    pub request_id: String,
    pub candidate_id: String,
    pub job_reference: String,
    pub quality_status: MusicQualityStatus,
    pub idempotent_replay: bool,
}

/// Stable facade error retaining the concrete authority that rejected the request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MusicGenerationEntryError {
    Arrangement(MusicArrangementError),
    ModelRuntime(ModelRuntimeError),
    Provider(AiProviderError),
    PromptWriter(ExpertGenerationError),
    Delivery(MusicArrangementDeliveryAdmissionError),
}

impl MusicGenerationEntryError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::Arrangement(error) => error.stable_code(),
            Self::ModelRuntime(error) => error.stable_code(),
            Self::Provider(error) => error.stable_code(),
            Self::PromptWriter(error) => error.stable_code(),
            Self::Delivery(error) => error.stable_code(),
        }
    }

    #[must_use]
    pub fn arrangement_error(&self) -> Option<&MusicArrangementError> {
        match self {
            Self::Arrangement(error) => Some(error),
            _ => None,
        }
    }

    #[must_use]
    pub fn model_runtime_error(&self) -> Option<&ModelRuntimeError> {
        match self {
            Self::ModelRuntime(error) => Some(error),
            _ => None,
        }
    }
}

impl fmt::Display for MusicGenerationEntryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Arrangement(error) => Display::fmt(error, formatter),
            Self::ModelRuntime(error) => Display::fmt(error, formatter),
            Self::Provider(error) => Display::fmt(error, formatter),
            Self::PromptWriter(error) => Display::fmt(error, formatter),
            Self::Delivery(error) => Display::fmt(error, formatter),
        }
    }
}

impl std::error::Error for MusicGenerationEntryError {}

/// Shared application authority for every Batch 2 music entry point.
#[derive(Clone)]
pub struct MusicGenerationEntryService {
    compiler: ArrangementCompiler,
    prepare_and_submit: PrepareAndSubmitMusicGeneration,
    model_runtime: Arc<dyn ModelRuntimePort>,
    ai_provider_service: AiProviderService,
    prompt_writer: ExpertGenerationService,
    delivery_admission: Arc<dyn MusicArrangementDeliveryAdmissionPort>,
}

impl fmt::Debug for MusicGenerationEntryService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MusicGenerationEntryService")
            .field("compiler", &self.compiler)
            .finish_non_exhaustive()
    }
}

impl MusicGenerationEntryService {
    #[must_use]
    pub fn new(
        compiler: ArrangementCompiler,
        prepare_and_submit: PrepareAndSubmitMusicGeneration,
        model_runtime: Arc<dyn ModelRuntimePort>,
        ai_provider_service: AiProviderService,
        prompt_writer: ExpertGenerationService,
        delivery_admission: Arc<dyn MusicArrangementDeliveryAdmissionPort>,
    ) -> Self {
        Self {
            compiler,
            prepare_and_submit,
            model_runtime,
            ai_provider_service,
            prompt_writer,
            delivery_admission,
        }
    }

    /// Compiles a preview locally.  No ModelPack admission, provider lookup, persistence, queue,
    /// dispatcher, or audio operation is reachable through this method.
    pub fn preview(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<MusicArrangementPreviewV2, MusicGenerationEntryError> {
        if request.product_mode != ProductMode::Expert {
            return Err(MusicGenerationEntryError::Arrangement(
                MusicArrangementError::plan_invalid(
                    request,
                    "product_mode",
                    "local arrangement preview is restricted to Expert drafts",
                ),
            ));
        }
        let compiled = self
            .compiler
            .compile(request)
            .map_err(MusicGenerationEntryError::Arrangement)?;
        Ok(MusicArrangementPreviewV2::from((&compiled, request)))
    }

    /// Submits a simple or advanced v2 request through the same authoritative Batch 1 use case.
    /// It deliberately rejects all currently unavailable guarded/section/layer routes before any
    /// legacy engine parameters can be constructed by the infrastructure adapter.
    pub fn submit(
        &self,
        request: &MusicGenerationRequestV2,
        context: Option<MusicArrangementOrchestrationContextV1>,
    ) -> Result<MusicGenerationSubmissionV2, MusicGenerationEntryError> {
        self.local_preflight(request, context.as_ref())?;
        self.admit_modelpack()?;
        self.admit_execution(request)?;
        let prepared = self
            .prepare_and_submit
            .prepare_and_submit_with_context(request, context)
            .map_err(MusicGenerationEntryError::Arrangement)?;
        submission_from_prepared(prepared, request)
    }

    /// Expert submission ordering is intentionally fixed:
    /// strict local draft → local plan/context/project checks → persisted replay check → ModelPack
    /// → route → provider resolution → Prompt Writer text → local final assembly → Batch 1
    /// prepare/submit. A persisted replay with no requested provider deliberately reuses its
    /// stored resolved provider and text without querying a newly configured default.
    pub fn submit_expert(
        &self,
        draft_request: &MusicGenerationRequestV2,
        provider_id: Option<&str>,
        context: Option<MusicArrangementOrchestrationContextV1>,
    ) -> Result<MusicGenerationSubmissionV2, MusicGenerationEntryError> {
        if draft_request.product_mode != ProductMode::Expert {
            return Err(MusicGenerationEntryError::Arrangement(
                MusicArrangementError::plan_invalid(
                    draft_request,
                    "product_mode",
                    "submit_expert requires product_mode=expert",
                ),
            ));
        }
        if draft_request.lyrics.is_some() {
            return Err(MusicGenerationEntryError::Arrangement(
                MusicArrangementError::plan_invalid(
                    draft_request,
                    "lyrics",
                    "expert draft lyrics must be null; Prompt Writer is the only source of prompt and lyrics text",
                ),
            ));
        }
        self.local_preflight(draft_request, context.as_ref())?;
        self.admit_modelpack()?;
        self.admit_execution(draft_request)?;
        if let Some(prepared) = self
            .prepare_and_submit
            .replay_expert_if_present(draft_request, provider_id, context.as_ref())
            .map_err(MusicGenerationEntryError::Arrangement)?
        {
            return submission_from_prepared(prepared, draft_request);
        }
        let providers = self
            .ai_provider_service
            .list()
            .map_err(MusicGenerationEntryError::Provider)?;
        let provider = select_ai_provider(&providers, provider_id)
            .map_err(MusicGenerationEntryError::PromptWriter)?;
        let draft_fingerprint =
            canonical_expert_draft_fingerprint(draft_request, &provider.id, context.as_ref())
                .map_err(MusicGenerationEntryError::Arrangement)?;
        let text = self
            .prompt_writer
            .write_prompt_text(&draft_request.description, &provider)
            .map_err(MusicGenerationEntryError::PromptWriter)?;
        let mut final_request = draft_request.clone();
        final_request.description = text.prompt().to_owned();
        final_request.lyrics = text.lyrics().map(str::to_owned);
        // The remote text cannot alter product controls. It must still satisfy local lexical and
        // v2 semantic validation before any durable pending record is written. In particular,
        // a vocal Prompt Writer result may never leave a candidate/outbox with null, blank, or
        // adapter-sentinel lyrics.
        validate_execution_vocal_lyrics(&final_request)
            .map_err(MusicGenerationEntryError::Arrangement)?;
        self.compiler
            .compile(&final_request)
            .map_err(MusicGenerationEntryError::Arrangement)?;
        validate_ace_duration(&final_request).map_err(MusicGenerationEntryError::Arrangement)?;
        let prepared = self
            .prepare_and_submit
            .prepare_and_submit_with_context_and_expert_draft(
                &final_request,
                context,
                Some(draft_fingerprint),
                Some(provider.id.clone()),
            )
            .map_err(MusicGenerationEntryError::Arrangement)?;
        submission_from_prepared(prepared, &final_request)
    }

    /// Returns only candidate-state projections sourced from the strict persisted aggregate.
    pub fn list_candidates(
        &self,
    ) -> Result<Vec<MusicArrangementCandidateProjectionV2>, MusicGenerationEntryError> {
        self.prepare_and_submit
            .list_candidates()
            .map_err(MusicGenerationEntryError::Arrangement)
    }

    fn local_preflight(
        &self,
        request: &MusicGenerationRequestV2,
        context: Option<&MusicArrangementOrchestrationContextV1>,
    ) -> Result<(), MusicGenerationEntryError> {
        request
            .validate()
            .map_err(MusicGenerationEntryError::Arrangement)?;
        if let Some(context) = context {
            context
                .validate()
                .map_err(MusicGenerationEntryError::Arrangement)?;
        }
        self.compiler
            .compile(request)
            .map_err(MusicGenerationEntryError::Arrangement)?;
        validate_ace_duration(request).map_err(MusicGenerationEntryError::Arrangement)?;
        self.delivery_admission
            .admit(context)
            .map_err(MusicGenerationEntryError::Delivery)?;
        self.prepare_and_submit
            .preflight_submission(request)
            .map_err(MusicGenerationEntryError::Arrangement)
    }

    fn admit_modelpack(&self) -> Result<(), MusicGenerationEntryError> {
        self.model_runtime
            .admit_capability(ModelRuntimeCapability::Music)
            .map_err(MusicGenerationEntryError::ModelRuntime)
    }

    fn admit_execution(
        &self,
        request: &MusicGenerationRequestV2,
    ) -> Result<(), MusicGenerationEntryError> {
        self.prepare_and_submit
            .admit_execution(request)
            .map(|_| ())
            .map_err(|error| match error {
                crate::MusicExecutionAdmissionError::ModelRuntime(error) => {
                    MusicGenerationEntryError::ModelRuntime(error)
                }
                crate::MusicExecutionAdmissionError::Arrangement(error) => {
                    MusicGenerationEntryError::Arrangement(error)
                }
            })
    }
}

fn validate_ace_duration(request: &MusicGenerationRequestV2) -> Result<(), MusicArrangementError> {
    let sample_rate = u64::from(PROJECT_SAMPLE_RATE_HZ);
    let maximum_frames = sample_rate * MAX_ACE_DURATION_SECONDS;
    if request.duration_frames % sample_rate != 0 || request.duration_frames > maximum_frames {
        return Err(MusicArrangementError::plan_invalid(
            request,
            "duration_frames",
            "current ACE single-mix execution requires an integral 1..=600 second duration at 48 kHz",
        ));
    }
    Ok(())
}

fn submission_from_prepared(
    prepared: crate::PreparedMusicGeneration,
    request: &MusicGenerationRequestV2,
) -> Result<MusicGenerationSubmissionV2, MusicGenerationEntryError> {
    let job_reference = prepared.job_reference().ok_or_else(|| {
        MusicGenerationEntryError::Arrangement(MusicArrangementError::plan_invalid(
            request,
            "dispatch.receipt",
            "accepted music submission is missing its durable job receipt",
        ))
    })?;
    Ok(MusicGenerationSubmissionV2 {
        request_id: request.request_id.clone(),
        candidate_id: prepared.candidate_id().to_owned(),
        job_reference: job_reference.to_owned(),
        quality_status: prepared.record().quality_status(),
        idempotent_replay: prepared.is_idempotent_replay(),
    })
}

/// Compile-time guard documenting that the dispatcher receives this exact persisted projection,
/// rather than a UI or MCP transport shape.
fn _execution_projection_marker(_: &MusicArrangementExecutionProjectionV1) {}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::validate_ace_duration;
    use crate::{
        ArrangementRouteComponentV1, ArrangementRouteDependencySnapshotV1,
        ArrangementRouteRequestV1, ArrangementRouteStatus, DensityProfileId,
        MusicArrangementDeliveryConflictPolicyV1, MusicArrangementDeliveryV1,
        MusicArrangementOrchestrationContextV1, MusicGenerationRequestV2, ProductMode,
        QualityPolicy, ReferenceScope, RenderScope, StyleProfileId, resolve_arrangement_route_v1,
    };

    fn expert_request() -> MusicGenerationRequestV2 {
        serde_json::from_value(json!({
            "schema_version": "2.0.0",
            "request_id": "music-request-v2-0123456789abcdef",
            "project_id": "550e8400-e29b-41d4-a716-446655440000",
            "product_mode": "expert",
            "style_profile_id": "rock-balanced-v1",
            "quality_policy": "candidate_only",
            "render_scope": "full_song",
            "render_target": null,
            "density_profile_id": "balanced-v1",
            "intentional_minimal_reason": null,
            "vocal_performance": {
                "presence": "instrumental",
                "delivery": null,
                "foreground_priority": "none"
            },
            "advanced_controls": null,
            "arrangement_contract_version": "1.0.0",
            "duration_frames": 480000,
            "description": "bright instrumental rock candidate",
            "lyrics": null,
            "reference_use": { "asset_id": null, "scope": "none" },
            "parent_candidate_sha256": null
        }))
        .expect("valid expert test request")
    }

    #[test]
    fn pure_route_matrix_keeps_only_generic_internal_candidate_ready() {
        let dependencies = ArrangementRouteDependencySnapshotV1::new(
            "test-arrangement-pack",
            "1.0.0",
            "a".repeat(64),
            [ArrangementRouteComponentV1::AceSingleMixRuntime],
        )
        .expect("generic test dependency");
        let supported = ArrangementRouteRequestV1::new(
            ProductMode::Expert,
            StyleProfileId::RockBalancedV1,
            QualityPolicy::CandidateOnly,
            RenderScope::FullSong,
            DensityProfileId::BalancedV1,
            false,
            ReferenceScope::None,
        )
        .expect("internal generic candidate request");
        assert_eq!(
            resolve_arrangement_route_v1(&supported, &dependencies).status,
            ArrangementRouteStatus::Ready
        );

        let mut simple = supported.clone();
        simple.product_mode = ProductMode::Simple;
        simple.quality_policy = QualityPolicy::ArrangementGuarded;
        assert_eq!(
            resolve_arrangement_route_v1(&simple, &dependencies).status,
            ArrangementRouteStatus::Blocked
        );

        let mut advanced = supported.clone();
        advanced.product_mode = ProductMode::Advanced;
        advanced.quality_policy = QualityPolicy::ArrangementGuarded;
        assert_eq!(
            resolve_arrangement_route_v1(&advanced, &dependencies).status,
            ArrangementRouteStatus::Blocked
        );

        let mut section = supported.clone();
        section.render_scope = RenderScope::Section;
        assert_eq!(
            resolve_arrangement_route_v1(&section, &dependencies).status,
            ArrangementRouteStatus::Blocked
        );

        let mut layer = supported;
        layer.render_scope = RenderScope::Layer;
        assert_eq!(
            resolve_arrangement_route_v1(&layer, &dependencies).status,
            ArrangementRouteStatus::Blocked
        );
    }

    #[test]
    fn ace_duration_is_local_and_integral_before_any_provider_or_dispatch_step() {
        let request = expert_request();
        assert!(validate_ace_duration(&request).is_ok());

        let mut fractional_second = request.clone();
        fractional_second.duration_frames += 1;
        assert_eq!(
            validate_ace_duration(&fractional_second)
                .expect_err("fractional second")
                .stable_code(),
            "ARRANGEMENT_PLAN_INVALID"
        );

        let mut too_long = request;
        too_long.duration_frames = 601 * 48_000;
        assert_eq!(
            validate_ace_duration(&too_long)
                .expect_err("duration above ACE limit")
                .stable_code(),
            "ARRANGEMENT_PLAN_INVALID"
        );
    }

    #[test]
    fn expert_replay_fingerprint_binds_provider_every_draft_field_and_delivery_context() {
        let request = expert_request();
        let delivery = MusicArrangementDeliveryV1::new(
            "controller-output",
            "candidates/rock.wav",
            MusicArrangementDeliveryConflictPolicyV1::Fail,
        )
        .expect("delivery projection");
        let context = MusicArrangementOrchestrationContextV1::new(
            Some("workflow-001".to_owned()),
            Some(delivery),
        )
        .expect("orchestration context");

        let baseline =
            crate::canonical_expert_draft_fingerprint(&request, "writer-a", Some(&context))
                .expect("fingerprint");
        assert_ne!(
            baseline,
            crate::canonical_expert_draft_fingerprint(&request, "writer-b", Some(&context))
                .expect("different provider")
        );

        let mut edited = request;
        edited.description = "different user-controlled expert field".to_owned();
        assert_ne!(
            baseline,
            crate::canonical_expert_draft_fingerprint(&edited, "writer-a", Some(&context))
                .expect("different draft")
        );
        assert_ne!(
            baseline,
            crate::canonical_expert_draft_fingerprint(&edited, "writer-a", None)
                .expect("different delivery/origin context")
        );
    }
}
