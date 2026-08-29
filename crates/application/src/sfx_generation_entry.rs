use std::{collections::HashSet, fmt, sync::Arc};

use serde::{Deserialize, Serialize};

use crate::{
    GenerationError, GenerationService, JobId, SfxCategory, SfxGenerationParams,
    SfxMasteringProfile, SfxProductionIntentV1, SfxProductionMasteringProfile,
    SfxProductionRequestV1, canonical_sha256, sfx_production::deserialize_required_nullable,
};

const SFX_PROVIDER_SCHEMA_VERSION: &str = "1.0.0";
const SFX_PROVIDER_MAX_STEPS: u32 = 200;
const SFX_PROVIDER_MAX_CFG_MILLI: u32 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProviderLocality {
    LocalOffline,
    CloudRemote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProviderNegativePromptCapability {
    Supported,
    UnsupportedNoEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProviderDurationControl {
    Exact,
    Approximate,
    PostTrimRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProviderDeterministicSeedCapability {
    SupportedInternalOnly,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxPromptStrategy {
    OfficialCaptionShort,
    StructuredPhysicalEvent,
    IsolatedLayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProviderCategoryRouteStatus {
    Unqualified,
    DiagnosticOnly,
    SourceDevelopmentQualified,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderArtifactIdentityV1 {
    pub pack_id: String,
    pub revision: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderRuntimeIdentityV1 {
    pub profile_id: String,
    pub revision: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderPromptCapabilitiesV1 {
    pub positive_prompt: String,
    pub negative_prompt: SfxProviderNegativePromptCapability,
    pub strategies: Vec<SfxPromptStrategy>,
    pub duration_control: SfxProviderDurationControl,
    pub deterministic_seed: SfxProviderDeterministicSeedCapability,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderCategoryRouteV1 {
    pub category: SfxCategory,
    pub status: SfxProviderCategoryRouteStatus,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub qualification_report_id: Option<String>,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub qualification_report_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderCapabilityV1 {
    pub schema_version: String,
    pub capability_id: String,
    pub provider_id: String,
    pub display_name: String,
    pub adapter_id: String,
    pub locality: SfxProviderLocality,
    pub model: SfxProviderArtifactIdentityV1,
    pub runtime: SfxProviderRuntimeIdentityV1,
    pub prompt: SfxProviderPromptCapabilitiesV1,
    pub runtime_control_owner: String,
    pub category_routes: Vec<SfxProviderCategoryRouteV1>,
    pub network_audio_allowed: bool,
    pub no_implicit_provider_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxPromptSegmentsV1 {
    pub core_source: String,
    pub action: String,
    pub material_or_energy: String,
    pub temporal_shape: String,
    pub perspective: String,
    pub space: String,
    pub recording_character: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxPromptNegativeStatus {
    CompiledSupported,
    OmittedUnsupportedNoEffect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxPromptNegativePlanV1 {
    pub status: SfxPromptNegativeStatus,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub text: Option<String>,
    pub source_constraints_preserved_in_review: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxPromptRuntimeBindingV1 {
    pub seed: u32,
    pub duration_ms: u32,
    pub runtime_profile_id: String,
    pub runtime_profile_sha256: String,
    pub controls_owned_by: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxCapabilityTranslationKind {
    NegativePrompt,
    Duration,
    SpatialDelivery,
    LoopContinuity,
    LayerRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxCapabilityTranslationStatus {
    Preserved,
    TranslatedExplicitly,
    OmittedUnsupported,
    BlockedUnsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxCapabilityTranslationV1 {
    pub capability: SfxCapabilityTranslationKind,
    pub source_value: String,
    pub provider_value: String,
    pub status: SfxCapabilityTranslationStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxPromptPlanV1 {
    pub schema_version: String,
    pub prompt_plan_id: String,
    pub intent_id: String,
    pub intent_sha256: String,
    pub capability_id: String,
    pub capability_sha256: String,
    pub provider_id: String,
    pub category: SfxCategory,
    pub strategy: SfxPromptStrategy,
    pub segments: SfxPromptSegmentsV1,
    pub compiled_positive_text: String,
    pub negative_prompt: SfxPromptNegativePlanV1,
    pub runtime_binding: SfxPromptRuntimeBindingV1,
    pub capability_translations: Vec<SfxCapabilityTranslationV1>,
    pub no_implicit_provider_fallback: bool,
    pub human_review_required: bool,
}

/// Provider-owned settings. They are returned only by trusted DI and are not part of the public
/// request. Integer milli-CFG keeps the durable candidate fingerprint free of floating-point
/// representation drift.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProviderRuntimeSettingsV1 {
    pub steps: u32,
    pub cfg_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxProviderCandidateDraftV1 {
    pub prompt_plan: SfxPromptPlanV1,
    pub runtime_settings: SfxProviderRuntimeSettingsV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxProviderBatchDraftV1 {
    pub capability: SfxProviderCapabilityV1,
    pub candidates: Vec<SfxProviderCandidateDraftV1>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxProviderPlanningFailure {
    pub code: String,
    pub message: String,
}

impl SfxProviderPlanningFailure {
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

pub trait SfxProviderPlanningPort: Send + Sync {
    /// Returns the provider-neutral, path-free category route projection used by public clients.
    /// Implementations must report unavailable state as data instead of asking clients to infer it.
    ///
    /// # Errors
    ///
    /// Returns a stable failure only when the provider profile itself cannot be projected.
    fn route_overview(&self) -> Result<SfxProductionRouteOverviewV1, SfxProviderPlanningFailure> {
        Err(SfxProviderPlanningFailure::new(
            "SFX_PROVIDER_OVERVIEW_UNAVAILABLE",
            "the configured planning port does not expose a route overview",
        ))
    }

    /// Produces a bounded provider-owned candidate plan without launching a model or writing audio.
    ///
    /// # Errors
    ///
    /// Returns a stable provider planning failure. The application validates every returned fact.
    fn plan_candidates(
        &self,
        intent: &SfxProductionIntentV1,
        candidate_count: u8,
    ) -> Result<SfxProviderBatchDraftV1, SfxProviderPlanningFailure>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProductionProviderAvailabilityV1 {
    Unavailable,
    AvailableUnapproved,
    Available,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProductionCategoryReadinessV1 {
    pub category: SfxCategory,
    pub status: SfxProviderCategoryRouteStatus,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub qualification_report_id: Option<String>,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub qualification_report_sha256: Option<String>,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProductionRouteOverviewV1 {
    pub schema_version: String,
    pub availability: SfxProductionProviderAvailabilityV1,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub blocker_code: Option<String>,
    pub categories: Vec<SfxProductionCategoryReadinessV1>,
    pub human_review_required: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxProductionEntryErrorCode {
    RequestInvalid,
    ProviderUnavailable,
    CapabilityInvalid,
    RouteUnqualified,
    PromptPlanInvalid,
    CandidatePlanInvalid,
    RequestConflict,
    Generation,
}

#[derive(Debug)]
pub struct SfxProductionEntryError {
    pub code: SfxProductionEntryErrorCode,
    pub field: &'static str,
    pub message: String,
    generation: Option<GenerationError>,
}

impl SfxProductionEntryError {
    #[must_use]
    pub fn stable_code(&self) -> &str {
        if let Some(generation) = &self.generation {
            return generation.stable_code();
        }
        match self.code {
            SfxProductionEntryErrorCode::RequestInvalid => "SFX_PRODUCTION_REQUEST_INVALID",
            SfxProductionEntryErrorCode::ProviderUnavailable => "SFX_PROVIDER_UNAVAILABLE",
            SfxProductionEntryErrorCode::CapabilityInvalid => "SFX_PROVIDER_CAPABILITY_INVALID",
            SfxProductionEntryErrorCode::RouteUnqualified => "SFX_PROVIDER_ROUTE_UNQUALIFIED",
            SfxProductionEntryErrorCode::PromptPlanInvalid => "SFX_PROMPT_PLAN_INVALID",
            SfxProductionEntryErrorCode::CandidatePlanInvalid => {
                "SFX_PRODUCTION_CANDIDATE_PLAN_INVALID"
            }
            SfxProductionEntryErrorCode::RequestConflict => "SFX_PRODUCTION_REQUEST_CONFLICT",
            SfxProductionEntryErrorCode::Generation => "SFX_PRODUCTION_GENERATION_FAILED",
        }
    }
}

impl fmt::Display for SfxProductionEntryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for SfxProductionEntryError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProductionCandidateReceiptV1 {
    pub candidate_index: u8,
    pub job_id: JobId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProductionBatchReceiptV1 {
    pub schema_version: String,
    pub request_id: String,
    pub request_fingerprint_sha256: String,
    pub candidate_count: u8,
    pub candidates: Vec<SfxProductionCandidateReceiptV1>,
    pub idempotent_replay: bool,
    pub human_review_required: bool,
}

#[derive(Clone)]
pub struct SfxProductionEntryService {
    generation: GenerationService,
    planner: Arc<dyn SfxProviderPlanningPort>,
}

impl fmt::Debug for SfxProductionEntryService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SfxProductionEntryService")
            .finish_non_exhaustive()
    }
}

impl SfxProductionEntryService {
    #[must_use]
    pub fn new(generation: GenerationService, planner: Arc<dyn SfxProviderPlanningPort>) -> Self {
        Self {
            generation,
            planner,
        }
    }

    /// Returns the same provider/category authority used by candidate planning without launching
    /// a worker or writing project state.
    ///
    /// # Errors
    ///
    /// Returns a stable provider failure when the frozen planning profile cannot be projected.
    pub fn route_overview(
        &self,
    ) -> Result<SfxProductionRouteOverviewV1, SfxProviderPlanningFailure> {
        let overview = self.planner.route_overview()?;
        validate_route_overview(&overview)?;
        Ok(overview)
    }

    /// Validates, plans, durably checkpoints, and dispatches one bounded SFX candidate batch.
    ///
    /// # Errors
    ///
    /// Returns a typed request, provider, route, candidate, persistence, ModelPack, or dispatcher
    /// error. Provider planning is skipped for an already accepted identical request.
    pub fn submit(
        &self,
        request: SfxProductionRequestV1,
    ) -> Result<SfxProductionBatchReceiptV1, SfxProductionEntryError> {
        request.validate().map_err(|error| {
            entry_error(
                SfxProductionEntryErrorCode::RequestInvalid,
                error.field,
                error.to_string(),
            )
        })?;
        let request_fingerprint_sha256 = hash(&request, "request")?;
        if let Some(existing) = self
            .generation
            .find_sfx_production_batch(&request.request_id, &request_fingerprint_sha256)
            .map_err(map_generation_error)?
        {
            return Ok(batch_receipt(
                &request,
                request_fingerprint_sha256,
                existing,
                true,
            ));
        }

        let draft = self
            .planner
            .plan_candidates(&request.intent, request.candidate_count)
            .map_err(|failure| {
                entry_error(
                    SfxProductionEntryErrorCode::ProviderUnavailable,
                    "provider",
                    format!("{}: {}", failure.code, failure.message),
                )
            })?;
        validate_capability_for_request(&draft.capability, &request.intent)?;
        if draft.candidates.len() != usize::from(request.candidate_count) {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                "candidate_count",
                "provider plan count does not match the requested bounded candidate count",
            ));
        }

        let intent_sha256 = hash(&request.intent, "intent")?;
        let capability_sha256 = hash(&draft.capability, "capability")?;
        let mut seeds = HashSet::with_capacity(draft.candidates.len());
        let mut candidates = Vec::with_capacity(draft.candidates.len());
        for (offset, candidate) in draft.candidates.into_iter().enumerate() {
            validate_prompt_plan(
                &candidate.prompt_plan,
                &request.intent,
                &draft.capability,
                &intent_sha256,
                &capability_sha256,
            )?;
            validate_runtime_settings(&candidate.runtime_settings)?;
            if !seeds.insert(candidate.prompt_plan.runtime_binding.seed) {
                return Err(entry_error(
                    SfxProductionEntryErrorCode::CandidatePlanInvalid,
                    "prompt_plan.runtime_binding.seed",
                    "provider candidate batch must use a distinct internal seed per candidate",
                ));
            }
            let candidate_index = u8::try_from(offset + 1).expect("candidate budget fits u8");
            let record = SfxProductionCandidateRecordV1 {
                schema_version: SFX_PROVIDER_SCHEMA_VERSION.to_owned(),
                parent_request_id: request.request_id.clone(),
                parent_request_fingerprint_sha256: request_fingerprint_sha256.clone(),
                workflow_id: request.workflow_id.clone(),
                candidate_index,
                candidate_count: request.candidate_count,
                intent: request.intent.clone(),
                intent_sha256: intent_sha256.clone(),
                capability: draft.capability.clone(),
                capability_sha256: capability_sha256.clone(),
                prompt_plan: candidate.prompt_plan,
                prompt_plan_sha256: String::new(),
                runtime_settings: candidate.runtime_settings,
            }
            .with_prompt_plan_hash()?;
            record.validate()?;
            candidates.push(record);
        }

        let outcome = self
            .generation
            .submit_sfx_production_batch(candidates)
            .map_err(map_generation_error)?;
        Ok(batch_receipt(
            &request,
            request_fingerprint_sha256,
            outcome.candidates,
            outcome.idempotent_replay,
        ))
    }
}

fn validate_route_overview(
    overview: &SfxProductionRouteOverviewV1,
) -> Result<(), SfxProviderPlanningFailure> {
    let categories = [
        SfxCategory::Ui,
        SfxCategory::Action,
        SfxCategory::Skill,
        SfxCategory::Weapon,
        SfxCategory::Impact,
        SfxCategory::Foley,
        SfxCategory::Ambience,
    ];
    let valid_blocker = match overview.availability {
        SfxProductionProviderAvailabilityV1::Available => overview.blocker_code.is_none(),
        SfxProductionProviderAvailabilityV1::Unavailable
        | SfxProductionProviderAvailabilityV1::AvailableUnapproved => overview
            .blocker_code
            .as_deref()
            .and_then(|value| value.strip_prefix("SFX_PROVIDER_"))
            .is_some_and(|suffix| {
                !suffix.is_empty()
                    && suffix.len() + "SFX_PROVIDER_".len() <= 96
                    && suffix.bytes().all(|byte| {
                        byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_'
                    })
            }),
    };
    let valid_routes = overview.categories.len() == categories.len()
        && overview
            .categories
            .iter()
            .zip(categories)
            .all(|(route, category)| {
                route.category == category
                    && !route.qualification_granted
                    && match route.status {
                        SfxProviderCategoryRouteStatus::SourceDevelopmentQualified => {
                            route
                                .qualification_report_id
                                .as_deref()
                                .is_some_and(|value| {
                                    !value.is_empty()
                                        && value.len() <= 128
                                        && value.bytes().enumerate().all(|(index, byte)| {
                                            byte.is_ascii_lowercase()
                                                || byte.is_ascii_digit()
                                                || (index > 0 && matches!(byte, b'.' | b'_' | b'-'))
                                        })
                                })
                                && route.qualification_report_sha256.as_deref().is_some_and(
                                    |value| {
                                        value.len() == 64
                                            && value.bytes().all(|byte| {
                                                byte.is_ascii_digit()
                                                    || (b'a'..=b'f').contains(&byte)
                                            })
                                    },
                                )
                        }
                        SfxProviderCategoryRouteStatus::Unqualified
                        | SfxProviderCategoryRouteStatus::DiagnosticOnly => {
                            route.qualification_report_id.is_none()
                                && route.qualification_report_sha256.is_none()
                        }
                    }
            });
    if overview.schema_version != SFX_PROVIDER_SCHEMA_VERSION
        || !overview.human_review_required
        || overview.qualification_granted
        || !valid_blocker
        || !valid_routes
    {
        return Err(SfxProviderPlanningFailure::new(
            "SFX_PROVIDER_OVERVIEW_INVALID",
            "provider route overview failed the application closure",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod route_overview_tests {
    use super::*;

    fn overview(blocker_code: &str) -> SfxProductionRouteOverviewV1 {
        SfxProductionRouteOverviewV1 {
            schema_version: SFX_PROVIDER_SCHEMA_VERSION.to_owned(),
            availability: SfxProductionProviderAvailabilityV1::Unavailable,
            blocker_code: Some(blocker_code.to_owned()),
            categories: [
                SfxCategory::Ui,
                SfxCategory::Action,
                SfxCategory::Skill,
                SfxCategory::Weapon,
                SfxCategory::Impact,
                SfxCategory::Foley,
                SfxCategory::Ambience,
            ]
            .into_iter()
            .map(|category| SfxProductionCategoryReadinessV1 {
                category,
                status: SfxProviderCategoryRouteStatus::DiagnosticOnly,
                qualification_report_id: None,
                qualification_report_sha256: None,
                qualification_granted: false,
            })
            .collect(),
            human_review_required: true,
            qualification_granted: false,
        }
    }

    #[test]
    fn route_overview_rejects_noncanonical_blockers_and_report_bindings() {
        validate_route_overview(&overview("SFX_PROVIDER_UNAVAILABLE")).expect("valid overview");
        for blocker in [
            "SFX_PROVIDER_",
            "SFX_PROVIDER_lower",
            "SFX_PROVIDER_BAD\nCODE",
        ] {
            let error = validate_route_overview(&overview(blocker)).expect_err(blocker);
            assert_eq!(error.code, "SFX_PROVIDER_OVERVIEW_INVALID");
        }

        let mut qualified = overview("SFX_PROVIDER_UNAVAILABLE");
        qualified.categories[0].status = SfxProviderCategoryRouteStatus::SourceDevelopmentQualified;
        qualified.categories[0].qualification_report_id = Some("Bad Report".to_owned());
        qualified.categories[0].qualification_report_sha256 = Some("a".repeat(64));
        assert_eq!(
            validate_route_overview(&qualified)
                .expect_err("unsafe report id")
                .code,
            "SFX_PROVIDER_OVERVIEW_INVALID"
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SfxProductionCandidateRecordV1 {
    schema_version: String,
    parent_request_id: String,
    parent_request_fingerprint_sha256: String,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    workflow_id: Option<String>,
    candidate_index: u8,
    candidate_count: u8,
    intent: SfxProductionIntentV1,
    intent_sha256: String,
    capability: SfxProviderCapabilityV1,
    capability_sha256: String,
    prompt_plan: SfxPromptPlanV1,
    prompt_plan_sha256: String,
    runtime_settings: SfxProviderRuntimeSettingsV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SfxProductionLedgerBatchOutcome {
    pub(crate) candidates: Vec<(u8, JobId)>,
    pub(crate) idempotent_replay: bool,
}

impl SfxProductionCandidateRecordV1 {
    fn with_prompt_plan_hash(mut self) -> Result<Self, SfxProductionEntryError> {
        self.prompt_plan_sha256 = hash(&self.prompt_plan, "prompt_plan")?;
        Ok(self)
    }

    pub(crate) fn validate(&self) -> Result<(), SfxProductionEntryError> {
        if self.schema_version != SFX_PROVIDER_SCHEMA_VERSION
            || self.candidate_count < 2
            || self.candidate_count > 8
            || self.candidate_index == 0
            || self.candidate_index > self.candidate_count
        {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                "candidate",
                "candidate identity or bounded batch position is invalid",
            ));
        }
        validate_id(
            "candidate.parent_request_id",
            &self.parent_request_id,
            SfxProductionEntryErrorCode::CandidatePlanInvalid,
        )?;
        if let Some(workflow_id) = &self.workflow_id {
            validate_id(
                "candidate.workflow_id",
                workflow_id,
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
            )?;
        }
        if !is_lower_sha256(&self.parent_request_fingerprint_sha256) {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                "candidate.parent_request_fingerprint_sha256",
                "must be a lowercase SHA-256",
            ));
        }
        self.intent.validate().map_err(|error| {
            entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                error.field,
                error.to_string(),
            )
        })?;
        let parent_request = SfxProductionRequestV1 {
            schema_version: SFX_PROVIDER_SCHEMA_VERSION.to_owned(),
            request_id: self.parent_request_id.clone(),
            workflow_id: self.workflow_id.clone(),
            candidate_count: self.candidate_count,
            intent: self.intent.clone(),
        };
        if hash(&parent_request, "request")? != self.parent_request_fingerprint_sha256 {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                "candidate.parent_request_fingerprint_sha256",
                "parent request fingerprint does not match the embedded public request facts",
            ));
        }
        let intent_sha256 = hash(&self.intent, "intent")?;
        let capability_sha256 = hash(&self.capability, "capability")?;
        if intent_sha256 != self.intent_sha256
            || capability_sha256 != self.capability_sha256
            || hash(&self.prompt_plan, "prompt_plan")? != self.prompt_plan_sha256
        {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                "candidate.hash",
                "candidate parent hashes do not match the embedded immutable facts",
            ));
        }
        validate_capability_for_request(&self.capability, &self.intent)?;
        validate_prompt_plan(
            &self.prompt_plan,
            &self.intent,
            &self.capability,
            &self.intent_sha256,
            &self.capability_sha256,
        )?;
        validate_runtime_settings(&self.runtime_settings)
    }

    pub(crate) fn parent_request_id(&self) -> &str {
        &self.parent_request_id
    }

    pub(crate) fn parent_request_fingerprint_sha256(&self) -> &str {
        &self.parent_request_fingerprint_sha256
    }

    pub(crate) const fn candidate_index(&self) -> u8 {
        self.candidate_index
    }

    pub(crate) const fn candidate_count(&self) -> u8 {
        self.candidate_count
    }

    pub(crate) fn candidate_fingerprint_sha256(&self) -> Result<String, SfxProductionEntryError> {
        hash(self, "candidate")
    }

    pub(crate) fn candidate_request_id(&self) -> Result<String, SfxProductionEntryError> {
        let fingerprint = self.candidate_fingerprint_sha256()?;
        Ok(format!(
            "sfx-production-{}-c{:02}",
            &fingerprint[..24],
            self.candidate_index
        ))
    }

    pub(crate) fn workflow_id(&self) -> Option<String> {
        self.workflow_id.clone()
    }

    pub(crate) fn intent_id(&self) -> &str {
        &self.intent.intent_id
    }

    pub(crate) fn intent(&self) -> &SfxProductionIntentV1 {
        &self.intent
    }

    pub(crate) fn intent_sha256(&self) -> &str {
        &self.intent_sha256
    }

    pub(crate) const fn category(&self) -> SfxCategory {
        self.intent.category
    }

    pub(crate) const fn target_duration_ms(&self) -> u32 {
        self.intent.design.temporal.target_ms
    }

    pub(crate) const fn loop_expected(&self) -> bool {
        self.intent.design.temporal.r#loop
    }

    pub(crate) fn prompt_plan_sha256(&self) -> &str {
        &self.prompt_plan_sha256
    }

    pub(crate) fn capability_sha256(&self) -> &str {
        &self.capability_sha256
    }

    pub(crate) fn project_generation_params(&self) -> SfxGenerationParams {
        SfxGenerationParams {
            prompt: self.prompt_plan.compiled_positive_text.clone(),
            negative: self
                .prompt_plan
                .negative_prompt
                .text
                .clone()
                .unwrap_or_default(),
            duration_seconds: f64::from(self.prompt_plan.runtime_binding.duration_ms) / 1_000.0,
            seed: u64::from(self.prompt_plan.runtime_binding.seed),
            steps: self.runtime_settings.steps,
            cfg: f64::from(self.runtime_settings.cfg_milli) / 1_000.0,
            mastering_profile: mastering_profile(self.intent.mastering_profile),
        }
    }

    pub(crate) fn validate_projection(
        &self,
        input: &SfxGenerationParams,
    ) -> Result<(), SfxProductionEntryError> {
        self.validate()?;
        if &self.project_generation_params() != input {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CandidatePlanInvalid,
                "candidate.engine_projection",
                "persisted provider plan does not close with the engine input",
            ));
        }
        Ok(())
    }
}

fn batch_receipt(
    request: &SfxProductionRequestV1,
    request_fingerprint_sha256: String,
    candidates: Vec<(u8, JobId)>,
    idempotent_replay: bool,
) -> SfxProductionBatchReceiptV1 {
    SfxProductionBatchReceiptV1 {
        schema_version: SFX_PROVIDER_SCHEMA_VERSION.to_owned(),
        request_id: request.request_id.clone(),
        request_fingerprint_sha256,
        candidate_count: request.candidate_count,
        candidates: candidates
            .into_iter()
            .map(
                |(candidate_index, job_id)| SfxProductionCandidateReceiptV1 {
                    candidate_index,
                    job_id,
                },
            )
            .collect(),
        idempotent_replay,
        human_review_required: true,
    }
}

fn validate_capability_for_request(
    capability: &SfxProviderCapabilityV1,
    intent: &SfxProductionIntentV1,
) -> Result<(), SfxProductionEntryError> {
    capability.validate()?;
    if capability.locality != SfxProviderLocality::LocalOffline || capability.network_audio_allowed
    {
        return Err(entry_error(
            SfxProductionEntryErrorCode::CapabilityInvalid,
            "capability.locality",
            "Batch 1 admits only local-offline providers with network audio disabled",
        ));
    }
    let route = capability
        .category_routes
        .iter()
        .find(|route| route.category == intent.category)
        .ok_or_else(|| {
            entry_error(
                SfxProductionEntryErrorCode::RouteUnqualified,
                "capability.category_routes",
                "provider has no route for the requested category",
            )
        })?;
    if route.status != SfxProviderCategoryRouteStatus::SourceDevelopmentQualified {
        return Err(entry_error(
            SfxProductionEntryErrorCode::RouteUnqualified,
            "capability.category_routes.status",
            "provider category route is not source-development qualified",
        ));
    }
    if capability.prompt.deterministic_seed
        != SfxProviderDeterministicSeedCapability::SupportedInternalOnly
    {
        return Err(entry_error(
            SfxProductionEntryErrorCode::CapabilityInvalid,
            "capability.prompt.deterministic_seed",
            "a qualified production route must support frozen internal seeds",
        ));
    }
    Ok(())
}

impl SfxProviderCapabilityV1 {
    /// Validates the strict provider snapshot independently from a public request.
    ///
    /// # Errors
    ///
    /// Returns a capability error for malformed identities, evidence, route coverage, or false
    /// control claims.
    pub fn validate(&self) -> Result<(), SfxProductionEntryError> {
        if self.schema_version != SFX_PROVIDER_SCHEMA_VERSION
            || self.prompt.positive_prompt != "supported"
            || self.runtime_control_owner != "verified_provider_profile"
            || !self.no_implicit_provider_fallback
        {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CapabilityInvalid,
                "capability",
                "provider capability constants are invalid",
            ));
        }
        for (field, value) in [
            ("capability.capability_id", self.capability_id.as_str()),
            ("capability.provider_id", self.provider_id.as_str()),
            ("capability.adapter_id", self.adapter_id.as_str()),
            ("capability.model.pack_id", self.model.pack_id.as_str()),
            (
                "capability.runtime.profile_id",
                self.runtime.profile_id.as_str(),
            ),
        ] {
            validate_id(field, value, SfxProductionEntryErrorCode::CapabilityInvalid)?;
        }
        for (field, value) in [
            ("capability.display_name", self.display_name.as_str()),
            ("capability.model.revision", self.model.revision.as_str()),
            (
                "capability.runtime.revision",
                self.runtime.revision.as_str(),
            ),
        ] {
            validate_safe_text(
                field,
                value,
                240,
                SfxProductionEntryErrorCode::CapabilityInvalid,
            )?;
        }
        validate_sha256("capability.model.sha256", &self.model.sha256)?;
        validate_sha256("capability.runtime.sha256", &self.runtime.sha256)?;
        if self.prompt.strategies.is_empty()
            || self.prompt.strategies.len() > 3
            || self.prompt.strategies.iter().collect::<HashSet<_>>().len()
                != self.prompt.strategies.len()
        {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CapabilityInvalid,
                "capability.prompt.strategies",
                "must contain one to three unique prompt strategies",
            ));
        }
        if self.category_routes.len() != 7 {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CapabilityInvalid,
                "capability.category_routes",
                "must cover all seven categories exactly once",
            ));
        }
        let categories: HashSet<_> = self
            .category_routes
            .iter()
            .map(|route| route.category)
            .collect();
        if categories.len() != 7
            || ![
                SfxCategory::Ui,
                SfxCategory::Action,
                SfxCategory::Skill,
                SfxCategory::Weapon,
                SfxCategory::Impact,
                SfxCategory::Foley,
                SfxCategory::Ambience,
            ]
            .into_iter()
            .all(|category| categories.contains(&category))
        {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CapabilityInvalid,
                "capability.category_routes",
                "must cover all seven categories exactly once",
            ));
        }
        for route in &self.category_routes {
            let evidence = match (
                route.qualification_report_id.as_deref(),
                route.qualification_report_sha256.as_deref(),
            ) {
                (Some(id), Some(sha256)) => {
                    validate_id(
                        "capability.category_routes.qualification_report_id",
                        id,
                        SfxProductionEntryErrorCode::CapabilityInvalid,
                    )?;
                    validate_sha256(
                        "capability.category_routes.qualification_report_sha256",
                        sha256,
                    )?;
                    true
                }
                (None, None) => false,
                _ => {
                    return Err(entry_error(
                        SfxProductionEntryErrorCode::CapabilityInvalid,
                        "capability.category_routes",
                        "qualification report id and hash must be paired",
                    ));
                }
            };
            if (route.status == SfxProviderCategoryRouteStatus::SourceDevelopmentQualified)
                != evidence
            {
                return Err(entry_error(
                    SfxProductionEntryErrorCode::CapabilityInvalid,
                    "capability.category_routes",
                    "only a qualified route may carry complete qualification evidence",
                ));
            }
        }
        if self.locality == SfxProviderLocality::LocalOffline && self.network_audio_allowed {
            return Err(entry_error(
                SfxProductionEntryErrorCode::CapabilityInvalid,
                "capability.network_audio_allowed",
                "local-offline capability must disable network audio",
            ));
        }
        Ok(())
    }
}

fn validate_prompt_plan(
    plan: &SfxPromptPlanV1,
    intent: &SfxProductionIntentV1,
    capability: &SfxProviderCapabilityV1,
    intent_sha256: &str,
    capability_sha256: &str,
) -> Result<(), SfxProductionEntryError> {
    if plan.schema_version != SFX_PROVIDER_SCHEMA_VERSION
        || !plan.no_implicit_provider_fallback
        || !plan.human_review_required
        || !plan.negative_prompt.source_constraints_preserved_in_review
    {
        return Err(entry_error(
            SfxProductionEntryErrorCode::PromptPlanInvalid,
            "prompt_plan",
            "PromptPlan constants are invalid",
        ));
    }
    validate_id(
        "prompt_plan.prompt_plan_id",
        &plan.prompt_plan_id,
        SfxProductionEntryErrorCode::PromptPlanInvalid,
    )?;
    if plan.intent_id != intent.intent_id
        || plan.intent_sha256 != intent_sha256
        || plan.capability_id != capability.capability_id
        || plan.capability_sha256 != capability_sha256
        || plan.provider_id != capability.provider_id
        || plan.category != intent.category
        || plan.runtime_binding.duration_ms != intent.design.temporal.target_ms
        || plan.runtime_binding.runtime_profile_id != capability.runtime.profile_id
        || plan.runtime_binding.runtime_profile_sha256 != capability.runtime.sha256
        || plan.runtime_binding.controls_owned_by != "verified_provider_profile"
        || plan.runtime_binding.seed == 0
        || plan.runtime_binding.seed > 2_147_483_647
        || !capability.prompt.strategies.contains(&plan.strategy)
    {
        return Err(entry_error(
            SfxProductionEntryErrorCode::PromptPlanInvalid,
            "prompt_plan.closure",
            "PromptPlan does not close with the intent, capability, or runtime profile",
        ));
    }
    for (field, value, maximum) in [
        (
            "prompt_plan.segments.core_source",
            plan.segments.core_source.as_str(),
            320,
        ),
        (
            "prompt_plan.segments.action",
            plan.segments.action.as_str(),
            320,
        ),
        (
            "prompt_plan.segments.material_or_energy",
            plan.segments.material_or_energy.as_str(),
            320,
        ),
        (
            "prompt_plan.segments.temporal_shape",
            plan.segments.temporal_shape.as_str(),
            320,
        ),
        (
            "prompt_plan.segments.perspective",
            plan.segments.perspective.as_str(),
            320,
        ),
        (
            "prompt_plan.segments.space",
            plan.segments.space.as_str(),
            320,
        ),
        (
            "prompt_plan.segments.recording_character",
            plan.segments.recording_character.as_str(),
            320,
        ),
        (
            "prompt_plan.compiled_positive_text",
            plan.compiled_positive_text.as_str(),
            1_200,
        ),
    ] {
        validate_safe_text(
            field,
            value,
            maximum,
            SfxProductionEntryErrorCode::PromptPlanInvalid,
        )?;
    }
    match capability.prompt.negative_prompt {
        SfxProviderNegativePromptCapability::UnsupportedNoEffect => {
            if plan.negative_prompt.status != SfxPromptNegativeStatus::OmittedUnsupportedNoEffect
                || plan.negative_prompt.text.is_some()
            {
                return Err(entry_error(
                    SfxProductionEntryErrorCode::PromptPlanInvalid,
                    "prompt_plan.negative_prompt",
                    "unsupported negative prompt must be omitted and null",
                ));
            }
        }
        SfxProviderNegativePromptCapability::Supported => {
            let text = plan.negative_prompt.text.as_deref().ok_or_else(|| {
                entry_error(
                    SfxProductionEntryErrorCode::PromptPlanInvalid,
                    "prompt_plan.negative_prompt.text",
                    "supported negative prompt requires compiled text",
                )
            })?;
            if plan.negative_prompt.status != SfxPromptNegativeStatus::CompiledSupported {
                return Err(entry_error(
                    SfxProductionEntryErrorCode::PromptPlanInvalid,
                    "prompt_plan.negative_prompt.status",
                    "supported negative prompt requires compiled_supported",
                ));
            }
            validate_safe_text(
                "prompt_plan.negative_prompt.text",
                text,
                1_200,
                SfxProductionEntryErrorCode::PromptPlanInvalid,
            )?;
        }
    }
    if plan.capability_translations.is_empty() || plan.capability_translations.len() > 16 {
        return Err(entry_error(
            SfxProductionEntryErrorCode::PromptPlanInvalid,
            "prompt_plan.capability_translations",
            "must contain one to sixteen explicit capability translations",
        ));
    }
    for translation in &plan.capability_translations {
        validate_safe_text(
            "prompt_plan.capability_translations.source_value",
            &translation.source_value,
            320,
            SfxProductionEntryErrorCode::PromptPlanInvalid,
        )?;
        validate_safe_text(
            "prompt_plan.capability_translations.provider_value",
            &translation.provider_value,
            320,
            SfxProductionEntryErrorCode::PromptPlanInvalid,
        )?;
    }
    Ok(())
}

fn validate_runtime_settings(
    settings: &SfxProviderRuntimeSettingsV1,
) -> Result<(), SfxProductionEntryError> {
    if settings.steps == 0
        || settings.steps > SFX_PROVIDER_MAX_STEPS
        || settings.cfg_milli > SFX_PROVIDER_MAX_CFG_MILLI
    {
        return Err(entry_error(
            SfxProductionEntryErrorCode::CandidatePlanInvalid,
            "runtime_settings",
            "provider-owned steps or CFG is outside the engine safety envelope",
        ));
    }
    Ok(())
}

fn mastering_profile(value: SfxProductionMasteringProfile) -> SfxMasteringProfile {
    match value {
        SfxProductionMasteringProfile::GeneralTransparent => {
            SfxMasteringProfile::GeneralTransparent
        }
        SfxProductionMasteringProfile::UiTonalSoft => SfxMasteringProfile::UiTonalSoft,
        SfxProductionMasteringProfile::MagicEnergy => SfxMasteringProfile::MagicEnergy,
        SfxProductionMasteringProfile::ProjectileWhoosh => SfxMasteringProfile::ProjectileWhoosh,
        SfxProductionMasteringProfile::ImpactHeavy => SfxMasteringProfile::ImpactHeavy,
        SfxProductionMasteringProfile::MaterialBright => SfxMasteringProfile::MaterialBright,
        SfxProductionMasteringProfile::AmbienceNatural => SfxMasteringProfile::AmbienceNatural,
        SfxProductionMasteringProfile::FoleyNatural => SfxMasteringProfile::FoleyNatural,
        SfxProductionMasteringProfile::LowFrequencyCinematic => {
            SfxMasteringProfile::LowFrequencyCinematic
        }
    }
}

fn validate_id(
    field: &'static str,
    value: &str,
    code: SfxProductionEntryErrorCode,
) -> Result<(), SfxProductionEntryError> {
    let mut characters = value.chars();
    let first = characters
        .next()
        .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit());
    let rest = characters.all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '.' | '_' | '-')
    });
    if value.is_empty() || value.len() > 128 || !first || !rest {
        return Err(entry_error(
            code,
            field,
            "must be a lowercase safe identifier up to 128 bytes",
        ));
    }
    Ok(())
}

fn validate_sha256(field: &'static str, value: &str) -> Result<(), SfxProductionEntryError> {
    if !is_lower_sha256(value) {
        return Err(entry_error(
            SfxProductionEntryErrorCode::CapabilityInvalid,
            field,
            "must be a lowercase SHA-256",
        ));
    }
    Ok(())
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn validate_safe_text(
    field: &'static str,
    value: &str,
    maximum: usize,
    code: SfxProductionEntryErrorCode,
) -> Result<(), SfxProductionEntryError> {
    let lowercase = value.to_ascii_lowercase();
    let unsafe_path = value.starts_with('/')
        || value.starts_with("\\\\")
        || (value.len() >= 3
            && value.as_bytes()[0].is_ascii_alphabetic()
            && value.as_bytes()[1] == b':'
            && matches!(value.as_bytes()[2], b'/' | b'\\'));
    let unsafe_text = value.chars().any(char::is_control)
        || value
            .chars()
            .any(|character| matches!(character, ';' | '&' | '|' | '`' | '$' | '<' | '>'))
        || lowercase.contains("http://")
        || lowercase.contains("https://")
        || lowercase.contains("../")
        || lowercase.contains("..\\");
    if value.trim().is_empty() || value.chars().count() > maximum || unsafe_path || unsafe_text {
        return Err(entry_error(
            code,
            field,
            "must be bounded safe text without paths URLs controls or shell metacharacters",
        ));
    }
    Ok(())
}

fn hash<T: Serialize>(value: &T, field: &'static str) -> Result<String, SfxProductionEntryError> {
    canonical_sha256(value).map_err(|error| {
        entry_error(
            SfxProductionEntryErrorCode::CandidatePlanInvalid,
            field,
            format!("canonical fingerprint failed: {error}"),
        )
    })
}

fn map_generation_error(error: GenerationError) -> SfxProductionEntryError {
    if matches!(error, GenerationError::RequestConflict(_)) {
        return entry_error(
            SfxProductionEntryErrorCode::RequestConflict,
            "request_id",
            error.to_string(),
        );
    }
    let message = error.to_string();
    SfxProductionEntryError {
        code: SfxProductionEntryErrorCode::Generation,
        field: "generation",
        message,
        generation: Some(error),
    }
}

fn entry_error(
    code: SfxProductionEntryErrorCode,
    field: &'static str,
    message: impl Into<String>,
) -> SfxProductionEntryError {
    SfxProductionEntryError {
        code,
        field,
        message: message.into(),
        generation: None,
    }
}
