use std::{
    collections::HashSet,
    f64::consts::PI,
    fmt,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use timbre_domain::{AssetId, ProjectAsset, ProjectAssetKind, RightsRecordId};

use crate::music_arrangement::sha256_hex;

pub const SYSTEM_INTERACTION_REGISTRY_SHA256: &str =
    "dd736db8174550479e0582182b019254fb51c1ff5284b662fa98005f4b9a2774";
pub const SYSTEM_INTERACTION_QUALIFICATION_SHA256: &str =
    "b99ba13ec1d6cdec0d63cf9f450742aedd74e79ea8bca6c904ee7d7a60f959e1";
pub const SYSTEM_INTERACTION_EVENT_QUALIFICATION_SHA256: &str =
    "9a585c4194808f7d75ee6c216c459d1f84b7f569d00a2bed0933d0f6ba2c59b0";
const SYSTEM_INTERACTION_EVENT_QUALIFICATION_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-qualification-registry.v1.json"
);
pub const SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_SHA256: &str =
    "d7ef910bfa296f237fd92b1abca9f703cc07f548044494a60d1fb92aec2ffa2a";
const SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-style-override.v1.json"
);
pub const SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_SHA256: &str =
    "5c96937183554b3db1a8fc5d273f66444814531d0e82cf6d77c17a80d0ba4749";
const SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-event-style-expansion.v1.json"
);
pub const SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_SHA256: &str =
    "addef019a02a524c28d8f44ba74328ca1301bc583e87c50f2afb88a28567b804";
const SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-reviewed-anchor-expansion.v1.json"
);
pub const SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_SHA256: &str =
    "7032638759346ab0d09d68043cae60a1c14e4d38e9f67e059b5f1f9a1541e43e";
const SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-cross-style-semantic-scope.v1.json"
);
pub const SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_SHA256: &str =
    "d2e9fbfa3b65b46622c7690ff9b21c70e2bd1ce091ccaf5fa52d4c115158e3fb";
const SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-sound-expression-authority.v1.json"
);
pub const SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_SHA256: &str =
    "013f4c8469c8ac7dec056f70167fec6ac42f8fd43243369d62ade02a5b5b4379";
const SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-sonic-family-authority.v1.json"
);
pub const SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256: &str =
    "1ae2ea183474f8dc569876dc8eddfcf71e19c0125032fcdf259263351310e80d";
const SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON: &str = include_str!(
    "../../../schemas/sfx/qualification/system-interaction-production-cell-registry.v2.json"
);
const SAMPLE_RATE_HZ: u32 = 48_000;
const TARGET_PEAK: f64 = 0.398_107_170_553_497_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionTemplateMode {
    Standard,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionEventId {
    Confirm,
    Error,
    Warning,
    Notification,
    ToggleOn,
    ToggleOff,
    PanelOpen,
    Hover,
    Select,
    ProgressIncrement,
    WorkflowStepAdvanced,
    DeleteCommit,
    PanelClose,
    Denied,
    Achievement,
}

/// Returns whether a development theme may bind a human review to one exact public style cell.
///
/// This mapping only authorizes the review target. It never grants production qualification and
/// it deliberately excludes themes currently paused by the checked-in vocabulary review status.
#[must_use]
pub fn system_interaction_theme_style_target_allowed(theme_id: &str, style_id: &str) -> bool {
    matches!(
        (theme_id, style_id),
        ("clean_digital", "crystal_tech--balanced")
            | ("dry_tactile", "mechanical_tactile--balanced")
            | ("chip_retro", "retro_pixel--balanced")
            | ("polymer_dimple", "soft_round--balanced")
            | ("porcelain_point", "luxury_glass--balanced")
            | ("raster_logic", "retro_pixel--balanced")
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionEventQualificationStatus {
    ProductionReady,
    ProductionRevalidationBlocked,
    ExperimentalUnqualified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SystemInteractionEventQualificationReason {
    Batch16HumanApproved,
    ExpandedEventNotPromoted,
    HumanTimbreComfortBelowThreshold,
    HumanSemanticUnstable,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionEventQualificationRecordV1 {
    event_id: String,
    status: SystemInteractionEventQualificationStatus,
    reason: SystemInteractionEventQualificationReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionEventQualificationRegistryV1 {
    schema_version: String,
    registry_id: String,
    events: Vec<SystemInteractionEventQualificationRecordV1>,
    machine_scores_can_promote: bool,
    qualification_granted_for_experimental_events: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionEventStyleOverrideRecordV1 {
    event_id: String,
    style_id: String,
    status: SystemInteractionEventQualificationStatus,
    renderer_version: String,
    reviewed_candidate_sha256: String,
    human_response_sha256: String,
    gain_db_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionEventStyleOverrideRegistryV1 {
    schema_version: String,
    registry_id: String,
    overrides: Vec<SystemInteractionEventStyleOverrideRecordV1>,
    machine_scores_can_promote: bool,
    qualification_granted_for_unlisted_cells: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionEventStyleExpansionCellV1 {
    event_id: String,
    style_id: String,
    status: SystemInteractionEventQualificationStatus,
    renderer_version: String,
    reviewed_candidate_sha256: String,
    human_response_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionCrossStyleSemanticEventV1 {
    event_id: String,
    allowed_style_ids: Vec<String>,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionCrossStyleSemanticScopeV1 {
    schema_version: String,
    scope_id: String,
    source_registry_payload_sha256: String,
    batch16_confirm_archetype_human_observation_file_sha256: String,
    batch28_neutral_event_human_response_file_sha256: String,
    batch33_warning_package_rejection_file_sha256: String,
    batch37_warning_human_response_file_sha256: String,
    batch37_warning_human_analysis_file_sha256: String,
    batch37_warning_reviewed_candidate_sha256: String,
    core_events: Vec<SystemInteractionCrossStyleSemanticEventV1>,
    qualified_core_cell_count: usize,
    qualified_total_cell_count: usize,
    machine_scores_can_promote: bool,
    unlisted_core_cells_qualified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionSoundExpressionAnchorV1 {
    event_id: String,
    style_id: String,
    status: SystemInteractionEventQualificationStatus,
    renderer_version: String,
    reviewed_candidate_sha256: String,
    human_response_sha256: String,
    human_analysis_sha256: String,
    architecture: String,
    generalization_proven: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionSoundExpressionAuthorityV1 {
    schema_version: String,
    authority_id: String,
    ai_role: String,
    production_synthesis_policy: String,
    new_mapping_max_candidate_count: usize,
    same_hypothesis_extension_allowed: bool,
    human_review_required_for_new_mapping: bool,
    generalization_from_exact_anchor_allowed: bool,
    anchors: Vec<SystemInteractionSoundExpressionAnchorV1>,
    retired_select_architectures: Vec<String>,
    machine_scores_can_promote: bool,
    qualification_granted_for_unlisted_cells: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionSonicFamilyCandidateProtocolV1 {
    family_variants_per_round: usize,
    same_hypothesis_extension_allowed: bool,
    automatic_family_audit_required_before_human_review: bool,
    human_review_required_for_suite_grant: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionRendererFamilyRecordV1 {
    event_id: String,
    renderer_family_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionSonicFamilyAuthorityV1 {
    schema_version: String,
    authority_id: String,
    scope_style_id: String,
    batch42_manifest_sha256: String,
    batch42_human_response_sha256: String,
    batch42_automatic_analysis_sha256: String,
    individual_event_semantics_granted: bool,
    suite_style_standard_granted: bool,
    machine_metrics_can_grant_suite_style: bool,
    anchor_selection_status: String,
    required_shared_dimensions: Vec<String>,
    allowed_event_specific_dimensions: Vec<String>,
    prohibited_shortcuts: Vec<String>,
    candidate_protocol: SystemInteractionSonicFamilyCandidateProtocolV1,
    frozen_batch42_event_structures: Vec<String>,
    current_renderer_families: Vec<SystemInteractionRendererFamilyRecordV1>,
    qualification_granted_for_unlisted_events: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionProductionBindingKind {
    LegacyExactHumanAudio,
    EventScoreV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionProductionCellV1 {
    event_id: String,
    style_id: String,
    renderer_family_id: String,
    production_wav_sha256: String,
    human_evidence_sha256: String,
    binding_kind: SystemInteractionProductionBindingKind,
    event_score_sha256: Option<String>,
    reviewed_lineage: Option<super::system_interaction_candidate_review::SystemInteractionReviewedCandidateAssetLineageV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SystemInteractionProductionCellSnapshotV1 {
    pub event_id: SystemInteractionEventId,
    pub style_id: String,
    pub renderer_family_id: String,
    pub production_wav_sha256: String,
    pub human_evidence_sha256: String,
    pub binding_kind: SystemInteractionProductionBindingKind,
    pub event_score_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionProductionCellRegistryV1 {
    schema_version: String,
    registry_id: String,
    revision_number: u32,
    previous_registry_sha256: String,
    event_score_contract_for_new_cells: String,
    legacy_exact_cell_count: usize,
    event_score_cell_count: usize,
    new_cells_require_event_score: bool,
    machine_scores_can_promote: bool,
    automatic_apply_allowed: bool,
    qualification_granted_for_unlisted_cells: bool,
    cells: Vec<SystemInteractionProductionCellV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionEventStyleExpansionRegistryV1 {
    schema_version: String,
    registry_id: String,
    cells: Vec<SystemInteractionEventStyleExpansionCellV1>,
    machine_scores_can_promote: bool,
    qualification_granted_for_unlisted_cells: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemInteractionReviewedAnchorExpansionRegistryV1 {
    schema_version: String,
    registry_id: String,
    cells: Vec<SystemInteractionEventStyleExpansionCellV1>,
    machine_scores_can_promote: bool,
    qualification_granted_for_unlisted_cells: bool,
}

impl SystemInteractionEventId {
    const ALL: [Self; 15] = [
        Self::Confirm,
        Self::Error,
        Self::Warning,
        Self::Notification,
        Self::ToggleOn,
        Self::ToggleOff,
        Self::PanelOpen,
        Self::Hover,
        Self::Select,
        Self::ProgressIncrement,
        Self::WorkflowStepAdvanced,
        Self::DeleteCommit,
        Self::PanelClose,
        Self::Denied,
        Self::Achievement,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Confirm => "confirm",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Notification => "notification",
            Self::ToggleOn => "toggle_on",
            Self::ToggleOff => "toggle_off",
            Self::PanelOpen => "panel_open",
            Self::Hover => "hover",
            Self::Select => "select",
            Self::ProgressIncrement => "progress_increment",
            Self::WorkflowStepAdvanced => "workflow_step_advanced",
            Self::DeleteCommit => "delete_commit",
            Self::PanelClose => "panel_close",
            Self::Denied => "denied",
            Self::Achievement => "achievement",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SystemInteractionLocale {
    ZhCn,
    EnUs,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionStandardTemplateV1 {
    pub event_id: SystemInteractionEventId,
    pub style_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionCustomTemplateV1 {
    pub description: String,
    pub locale: SystemInteractionLocale,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemInteractionTemplateRequestV1 {
    pub schema_version: String,
    pub request_id: String,
    pub mode: SystemInteractionTemplateMode,
    pub standard: Option<SystemInteractionStandardTemplateV1>,
    pub custom: Option<SystemInteractionCustomTemplateV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemInteractionResolutionEngine {
    StandardSelection,
    DeterministicTextV1,
    AiStructuredV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemInteractionTemplateResolutionV1 {
    pub schema_version: String,
    pub request_id: String,
    pub mode: SystemInteractionTemplateMode,
    pub event_id: SystemInteractionEventId,
    pub style_id: String,
    pub resolution_engine: SystemInteractionResolutionEngine,
    pub registry_payload_sha256: String,
    pub qualification_payload_sha256: String,
    pub event_qualification_payload_sha256: String,
    pub event_style_override_payload_sha256: String,
    pub event_style_expansion_payload_sha256: String,
    pub reviewed_anchor_expansion_payload_sha256: String,
    pub cross_style_semantic_scope_payload_sha256: String,
    pub sound_expression_authority_payload_sha256: String,
    pub sonic_family_authority_payload_sha256: String,
    pub production_ready: bool,
    pub suite_style_standard_granted: bool,
    pub raw_dsp_controls_exposed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionRenderedAudioV1 {
    pub resolution: SystemInteractionTemplateResolutionV1,
    pub wav_bytes: Vec<u8>,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
    pub production_cell_registry_sha256: String,
    pub production_binding_kind: SystemInteractionProductionBindingKind,
    pub event_score_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionAssetPersistenceError {
    message: String,
}

impl SystemInteractionAssetPersistenceError {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SystemInteractionAssetPersistenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SystemInteractionAssetPersistenceError {}

pub trait SystemInteractionManagedAssetWriterPort: Send + Sync {
    /// Atomically creates or verifies one application-owned project-relative WAV.
    ///
    /// # Errors
    ///
    /// Returns an error for an unsafe path, conflicting bytes, integrity failure, or I/O failure.
    fn write_verified(
        &self,
        relative_path: &str,
        bytes: &[u8],
        expected_sha256: &str,
    ) -> Result<(), SystemInteractionAssetPersistenceError>;
}

pub trait SystemInteractionManagedAssetReaderPort: Send + Sync {
    /// Reads one application-owned project-relative WAV and verifies its durable identity.
    ///
    /// # Errors
    ///
    /// Returns an error for an unsafe path, missing file, root escape, or SHA-256 drift.
    fn read_verified(
        &self,
        relative_path: &str,
        expected_sha256: &str,
    ) -> Result<Vec<u8>, SystemInteractionAssetPersistenceError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemInteractionProjectAssetRegistration {
    pub created: bool,
    pub project_revision: u64,
}

pub trait SystemInteractionProjectAssetRegistrarPort: Send + Sync {
    /// Registers a generated asset in the authoritative ProjectDocument using CAS.
    ///
    /// # Errors
    ///
    /// Returns an error when the asset identity conflicts or durable registration fails.
    fn register_generated_asset(
        &self,
        asset: ProjectAsset,
        saved_at: &str,
    ) -> Result<SystemInteractionProjectAssetRegistration, SystemInteractionAssetPersistenceError>;
}

pub trait SystemInteractionAssetClockPort: Send + Sync {
    fn now_rfc3339(&self) -> String;
}

#[derive(Debug, Default)]
pub struct SystemSystemInteractionAssetClock;

impl SystemInteractionAssetClockPort for SystemSystemInteractionAssetClock {
    fn now_rfc3339(&self) -> String {
        system_interaction_timestamp()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemInteractionTemplateAssetReceiptV1 {
    pub schema_version: String,
    pub request_id: String,
    pub event_id: SystemInteractionEventId,
    pub style_id: String,
    pub asset_id: String,
    pub media_sha256: String,
    pub bytes: u64,
    pub frame_count: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
    pub production_cell_registry_sha256: String,
    pub production_binding_kind: SystemInteractionProductionBindingKind,
    pub event_score_sha256: Option<String>,
    pub project_revision: u64,
    pub idempotent_replay: bool,
}

#[derive(Clone)]
pub struct SystemInteractionTemplateAssetService {
    template_service: SystemInteractionTemplateService,
    writer: Arc<dyn SystemInteractionManagedAssetWriterPort>,
    registrar: Arc<dyn SystemInteractionProjectAssetRegistrarPort>,
    clock: Arc<dyn SystemInteractionAssetClockPort>,
}

impl fmt::Debug for SystemInteractionTemplateAssetService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SystemInteractionTemplateAssetService")
            .finish_non_exhaustive()
    }
}

impl SystemInteractionTemplateAssetService {
    #[must_use]
    pub fn new(
        template_service: SystemInteractionTemplateService,
        writer: Arc<dyn SystemInteractionManagedAssetWriterPort>,
        registrar: Arc<dyn SystemInteractionProjectAssetRegistrarPort>,
        clock: Arc<dyn SystemInteractionAssetClockPort>,
    ) -> Self {
        Self {
            template_service,
            writer,
            registrar,
            clock,
        }
    }

    /// Renders, verifies, atomically writes, and registers one production-qualified template.
    ///
    /// # Errors
    ///
    /// Returns a stable fail-closed error for render, WAV integrity, managed storage, or
    /// ProjectDocument persistence failures.
    pub fn save(
        &self,
        request: &SystemInteractionTemplateRequestV1,
    ) -> Result<SystemInteractionTemplateAssetReceiptV1, SystemInteractionTemplateError> {
        let rendered = self.template_service.render(request)?;
        let frame_count = validate_managed_pcm24_wav(&rendered)?;
        let media_sha256 = sha256_hex(&rendered.wav_bytes);
        let identity = format!(
            "{}:{}:{}",
            rendered.resolution.event_id.as_str(),
            rendered.resolution.style_id,
            media_sha256
        );
        let asset_id =
            AssetId::parse(deterministic_document_uuid(&identity, "asset")).map_err(|error| {
                asset_persistence_invalid(format!("create system interaction asset id: {error}"))
            })?;
        let rights_record_id = RightsRecordId::parse(deterministic_document_uuid(
            &identity, "rights",
        ))
        .map_err(|error| {
            asset_persistence_invalid(format!(
                "create system interaction rights record id: {error}"
            ))
        })?;
        let relative_path = format!(
            "generated/system-interaction/{}--{}--{}.wav",
            rendered.resolution.event_id.as_str(),
            rendered.resolution.style_id,
            &media_sha256[..16]
        );
        self.writer
            .write_verified(&relative_path, &rendered.wav_bytes, &media_sha256)
            .map_err(|error| {
                asset_persistence_invalid(format!(
                    "persist system interaction WAV in managed project storage: {error}"
                ))
            })?;
        let asset = ProjectAsset::new(
            asset_id.clone(),
            ProjectAssetKind::Generated,
            relative_path,
            media_sha256.clone(),
            rights_record_id,
            u8::try_from(rendered.channels).map_err(|_| {
                asset_persistence_invalid("system interaction channel count is invalid")
            })?,
            frame_count,
        )
        .map_err(|error| {
            asset_persistence_invalid(format!("create system interaction project asset: {error}"))
        })?;
        let registration = self
            .registrar
            .register_generated_asset(asset, &self.clock.now_rfc3339())
            .map_err(|error| {
                asset_persistence_invalid(format!(
                    "register system interaction ProjectDocument asset: {error}"
                ))
            })?;
        Ok(SystemInteractionTemplateAssetReceiptV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: rendered.resolution.request_id,
            event_id: rendered.resolution.event_id,
            style_id: rendered.resolution.style_id,
            asset_id: asset_id.as_str().to_owned(),
            media_sha256,
            bytes: u64::try_from(rendered.wav_bytes.len()).unwrap_or(u64::MAX),
            frame_count,
            sample_rate_hz: rendered.sample_rate_hz,
            channels: rendered.channels,
            sample_width_bits: rendered.sample_width_bits,
            production_cell_registry_sha256: rendered.production_cell_registry_sha256,
            production_binding_kind: rendered.production_binding_kind,
            event_score_sha256: rendered.event_score_sha256,
            project_revision: registration.project_revision,
            idempotent_replay: !registration.created,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemInteractionTemplateErrorCode {
    RequestInvalid,
    UnsupportedStyle,
    AmbiguousDescription,
    DescriptionUnsupported,
    RenderFailed,
    AssetPersistenceFailed,
}

impl SystemInteractionTemplateErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RequestInvalid => "SYSTEM_INTERACTION_TEMPLATE_REQUEST_INVALID",
            Self::UnsupportedStyle => "SYSTEM_INTERACTION_STYLE_UNQUALIFIED",
            Self::AmbiguousDescription => "SYSTEM_INTERACTION_DESCRIPTION_AMBIGUOUS",
            Self::DescriptionUnsupported => "SYSTEM_INTERACTION_DESCRIPTION_UNSUPPORTED",
            Self::RenderFailed => "SYSTEM_INTERACTION_RENDER_FAILED",
            Self::AssetPersistenceFailed => "SYSTEM_INTERACTION_ASSET_PERSISTENCE_FAILED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionTemplateError {
    code: SystemInteractionTemplateErrorCode,
    message: String,
}

impl SystemInteractionTemplateError {
    fn new(code: SystemInteractionTemplateErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    #[must_use]
    pub const fn code(&self) -> SystemInteractionTemplateErrorCode {
        self.code
    }

    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        self.code.as_str()
    }
}

impl fmt::Display for SystemInteractionTemplateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SystemInteractionTemplateError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemInteractionAiSuggestionV1 {
    pub event_id: SystemInteractionEventId,
    pub style_id: String,
}

pub trait SystemInteractionAiResolverPort: Send + Sync {
    fn resolve_description(
        &self,
        description: &str,
        locale: SystemInteractionLocale,
    ) -> Result<SystemInteractionAiSuggestionV1, SystemInteractionTemplateError>;
}

#[derive(Clone, Default)]
pub struct SystemInteractionTemplateService {
    ai_resolver: Option<Arc<dyn SystemInteractionAiResolverPort>>,
}

impl fmt::Debug for SystemInteractionTemplateService {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SystemInteractionTemplateService")
            .field("ai_resolver_configured", &self.ai_resolver.is_some())
            .finish()
    }
}

impl SystemInteractionTemplateService {
    #[must_use]
    pub const fn new() -> Self {
        Self { ai_resolver: None }
    }

    #[must_use]
    pub fn with_ai_resolver(mut self, resolver: Arc<dyn SystemInteractionAiResolverPort>) -> Self {
        self.ai_resolver = Some(resolver);
        self
    }

    pub fn resolve(
        &self,
        request: &SystemInteractionTemplateRequestV1,
    ) -> Result<SystemInteractionTemplateResolutionV1, SystemInteractionTemplateError> {
        validate_request_identity(request)?;
        let (event_id, archetype, engine) = match request.mode {
            SystemInteractionTemplateMode::Standard => {
                let standard = request.standard.as_ref().ok_or_else(|| {
                    invalid("standard template payload is required in standard mode")
                })?;
                if request.custom.is_some() {
                    return Err(invalid(
                        "custom template payload must be null in standard mode",
                    ));
                }
                let archetype = Archetype::from_style_id(&standard.style_id)?;
                (
                    standard.event_id,
                    archetype,
                    SystemInteractionResolutionEngine::StandardSelection,
                )
            }
            SystemInteractionTemplateMode::Custom => {
                let custom = request
                    .custom
                    .as_ref()
                    .ok_or_else(|| invalid("custom template payload is required in custom mode"))?;
                if request.standard.is_some() {
                    return Err(invalid(
                        "standard template payload must be null in custom mode",
                    ));
                }
                validate_description(&custom.description)?;
                if let Some(resolver) = &self.ai_resolver {
                    let suggestion =
                        resolver.resolve_description(&custom.description, custom.locale)?;
                    let archetype = Archetype::from_style_id(&suggestion.style_id)?;
                    (
                        suggestion.event_id,
                        archetype,
                        SystemInteractionResolutionEngine::AiStructuredV1,
                    )
                } else {
                    let event_id = resolve_event(&custom.description)?;
                    let archetype = resolve_archetype(&custom.description)?;
                    (
                        event_id,
                        archetype,
                        SystemInteractionResolutionEngine::DeterministicTextV1,
                    )
                }
            }
        };
        ensure_event_style_is_production_ready(event_id, archetype.style_id())?;
        production_cell_binding(event_id, archetype.style_id())?;
        let sonic_family =
            decode_sonic_family_authority(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)?;
        Ok(SystemInteractionTemplateResolutionV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: request.request_id.clone(),
            mode: request.mode,
            event_id,
            style_id: archetype.style_id().to_owned(),
            resolution_engine: engine,
            registry_payload_sha256: SYSTEM_INTERACTION_REGISTRY_SHA256.to_owned(),
            qualification_payload_sha256: SYSTEM_INTERACTION_QUALIFICATION_SHA256.to_owned(),
            event_qualification_payload_sha256: SYSTEM_INTERACTION_EVENT_QUALIFICATION_SHA256
                .to_owned(),
            event_style_override_payload_sha256: SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_SHA256
                .to_owned(),
            event_style_expansion_payload_sha256: SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_SHA256
                .to_owned(),
            reviewed_anchor_expansion_payload_sha256:
                SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_SHA256.to_owned(),
            cross_style_semantic_scope_payload_sha256:
                SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_SHA256.to_owned(),
            sound_expression_authority_payload_sha256:
                SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_SHA256.to_owned(),
            sonic_family_authority_payload_sha256: SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_SHA256
                .to_owned(),
            production_ready: true,
            suite_style_standard_granted: sonic_family.suite_style_standard_granted,
            raw_dsp_controls_exposed: false,
        })
    }

    pub fn render(
        &self,
        request: &SystemInteractionTemplateRequestV1,
    ) -> Result<SystemInteractionRenderedAudioV1, SystemInteractionTemplateError> {
        let resolution = self.resolve(request)?;
        let archetype = Archetype::from_style_id(&resolution.style_id)?;
        let binding = production_cell_binding(resolution.event_id, archetype.style_id())?;
        let (wav_bytes, renderer_family_id) = match binding.binding_kind {
            SystemInteractionProductionBindingKind::LegacyExactHumanAudio => {
                let renderer_family = renderer_family_for(resolution.event_id, archetype);
                let wav_bytes = match renderer_family {
                    SystemInteractionRendererFamily::ReviewedSelectNeutral => {
                        render_reviewed_select_neutral()
                    }
                    SystemInteractionRendererFamily::ReviewedWarningNeutral => {
                        let (left, right) = render_reviewed_warning_neutral();
                        encode_pcm24_stereo_wav(&left, &right)
                    }
                    SystemInteractionRendererFamily::NotificationCrispNeutral => {
                        let (left, right) = render_notification_crisp_neutral();
                        encode_pcm24_stereo_wav(&left, &right)
                    }
                    SystemInteractionRendererFamily::MaterialNeutral => {
                        let (left, right) = render_material_neutral(resolution.event_id);
                        encode_pcm24_stereo_wav(&left, &right)
                    }
                    SystemInteractionRendererFamily::NonRegressionNeutral => {
                        render_non_regression_neutral(resolution.event_id)?
                    }
                    SystemInteractionRendererFamily::TemplateV2 => {
                        super::system_interaction_template_v2::render_system_interaction_v2(
                            resolution.event_id.as_str(),
                            archetype.style_id(),
                        )
                        .map_err(|error| {
                            SystemInteractionTemplateError::new(
                                SystemInteractionTemplateErrorCode::RenderFailed,
                                format!("reviewed v2 renderer failed: {error}"),
                            )
                        })?
                        .wav_bytes
                    }
                    SystemInteractionRendererFamily::GenericV1 => {
                        let (left, right) =
                            render_samples(EventSpec::from_id(resolution.event_id), archetype)?;
                        encode_pcm24_stereo_wav(&left, &right)
                    }
                };
                (wav_bytes, renderer_family.as_str())
            }
            SystemInteractionProductionBindingKind::EventScoreV1 => (
                render_score_bound_production_cell(&binding)?,
                "score-driven-v1",
            ),
        };
        let actual_sha256 = sha256_hex(&wav_bytes);
        if binding.renderer_family_id != renderer_family_id
            || binding.production_wav_sha256 != actual_sha256
        {
            return Err(SystemInteractionTemplateError::new(
                SystemInteractionTemplateErrorCode::RenderFailed,
                "rendered system interaction audio drifted from its exact production binding",
            ));
        }
        Ok(SystemInteractionRenderedAudioV1 {
            resolution,
            wav_bytes,
            sample_rate_hz: SAMPLE_RATE_HZ,
            channels: 2,
            sample_width_bits: 24,
            production_cell_registry_sha256: SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256
                .to_owned(),
            production_binding_kind: binding.binding_kind,
            event_score_sha256: binding.event_score_sha256,
        })
    }
}

fn render_score_bound_production_cell(
    binding: &SystemInteractionProductionCellV1,
) -> Result<Vec<u8>, SystemInteractionTemplateError> {
    let lineage = binding.reviewed_lineage.as_ref().ok_or_else(|| {
        event_qualification_invalid("event-score production binding lacks reviewed lineage")
    })?;
    super::system_interaction_candidate_review::validate_system_interaction_reviewed_candidate_lineage_identity(lineage)
        .map_err(|source| event_qualification_invalid(source.to_string()))?;
    let outcome = crate::SystemInteractionCandidatePipeline::new(
        crate::VerifiedSystemInteractionCandidateRenderer,
    )
    .execute(&lineage.anchor_score, &lineage.candidate_score)
    .map_err(|source| event_qualification_invalid(source.to_string()))?;
    if outcome.receipt() != &lineage.preflight_receipt {
        return Err(event_qualification_invalid(
            "event-score production preflight drifted from reviewed lineage",
        ));
    }
    outcome
        .into_review_candidate()
        .map(|approved| approved.wav_bytes().to_vec())
        .map_err(|source| event_qualification_invalid(source.to_string()))
}

fn invalid(message: impl Into<String>) -> SystemInteractionTemplateError {
    SystemInteractionTemplateError::new(SystemInteractionTemplateErrorCode::RequestInvalid, message)
}

fn event_qualification_invalid(message: impl Into<String>) -> SystemInteractionTemplateError {
    SystemInteractionTemplateError::new(SystemInteractionTemplateErrorCode::RenderFailed, message)
}

fn asset_persistence_invalid(message: impl Into<String>) -> SystemInteractionTemplateError {
    SystemInteractionTemplateError::new(
        SystemInteractionTemplateErrorCode::AssetPersistenceFailed,
        message,
    )
}

fn validate_managed_pcm24_wav(
    rendered: &SystemInteractionRenderedAudioV1,
) -> Result<u64, SystemInteractionTemplateError> {
    let bytes = &rendered.wav_bytes;
    if bytes.len() < 44 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(asset_persistence_invalid(
            "rendered system interaction payload is not a RIFF/WAVE file",
        ));
    }
    let riff_size = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| {
        asset_persistence_invalid("rendered system interaction RIFF size is unreadable")
    })?) as usize;
    if riff_size.checked_add(8) != Some(bytes.len()) {
        return Err(asset_persistence_invalid(
            "rendered system interaction RIFF size does not match its byte length",
        ));
    }
    let expected_block_align = rendered.channels.checked_mul(3).ok_or_else(|| {
        asset_persistence_invalid("rendered system interaction block alignment overflowed")
    })?;
    let expected_byte_rate = rendered
        .sample_rate_hz
        .checked_mul(u32::from(expected_block_align))
        .ok_or_else(|| {
            asset_persistence_invalid("rendered system interaction byte rate overflowed")
        })?;
    let mut offset = 12_usize;
    let mut saw_format = false;
    let mut data_size = None;
    while offset < bytes.len() {
        let header_end = offset.checked_add(8).ok_or_else(|| {
            asset_persistence_invalid("rendered system interaction chunk header overflowed")
        })?;
        if header_end > bytes.len() {
            return Err(asset_persistence_invalid(
                "rendered system interaction WAV has a truncated chunk header",
            ));
        }
        let chunk_id = &bytes[offset..offset + 4];
        let chunk_size =
            u32::from_le_bytes(bytes[offset + 4..header_end].try_into().map_err(|_| {
                asset_persistence_invalid("rendered system interaction chunk size is unreadable")
            })?) as usize;
        let payload_end = header_end.checked_add(chunk_size).ok_or_else(|| {
            asset_persistence_invalid("rendered system interaction chunk size overflowed")
        })?;
        if payload_end > bytes.len() {
            return Err(asset_persistence_invalid(
                "rendered system interaction WAV has a truncated chunk payload",
            ));
        }
        if chunk_id == b"fmt " {
            if saw_format || chunk_size < 16 {
                return Err(asset_persistence_invalid(
                    "rendered system interaction WAV has an invalid fmt chunk",
                ));
            }
            saw_format = true;
            let format =
                u16::from_le_bytes(bytes[header_end..header_end + 2].try_into().map_err(|_| {
                    asset_persistence_invalid("rendered system interaction format is unreadable")
                })?);
            let channels =
                u16::from_le_bytes(bytes[header_end + 2..header_end + 4].try_into().map_err(
                    |_| {
                        asset_persistence_invalid(
                            "rendered system interaction channel count is unreadable",
                        )
                    },
                )?);
            let sample_rate =
                u32::from_le_bytes(bytes[header_end + 4..header_end + 8].try_into().map_err(
                    |_| {
                        asset_persistence_invalid(
                            "rendered system interaction sample rate is unreadable",
                        )
                    },
                )?);
            let byte_rate =
                u32::from_le_bytes(bytes[header_end + 8..header_end + 12].try_into().map_err(
                    |_| {
                        asset_persistence_invalid(
                            "rendered system interaction byte rate is unreadable",
                        )
                    },
                )?);
            let block_align =
                u16::from_le_bytes(bytes[header_end + 12..header_end + 14].try_into().map_err(
                    |_| {
                        asset_persistence_invalid(
                            "rendered system interaction block alignment is unreadable",
                        )
                    },
                )?);
            let bits =
                u16::from_le_bytes(bytes[header_end + 14..header_end + 16].try_into().map_err(
                    |_| {
                        asset_persistence_invalid(
                            "rendered system interaction sample width is unreadable",
                        )
                    },
                )?);
            if format != 1
                || channels != rendered.channels
                || sample_rate != rendered.sample_rate_hz
                || byte_rate != expected_byte_rate
                || block_align != expected_block_align
                || bits != rendered.sample_width_bits
                || bits != 24
            {
                return Err(asset_persistence_invalid(
                    "rendered system interaction WAV format does not match PCM24 metadata",
                ));
            }
        } else if chunk_id == b"data" {
            if data_size.replace(chunk_size).is_some() {
                return Err(asset_persistence_invalid(
                    "rendered system interaction WAV contains duplicate data chunks",
                ));
            }
        }
        let padded_end = payload_end.checked_add(chunk_size % 2).ok_or_else(|| {
            asset_persistence_invalid("rendered system interaction chunk padding overflowed")
        })?;
        if padded_end > bytes.len() {
            return Err(asset_persistence_invalid(
                "rendered system interaction WAV has a missing odd-chunk pad byte",
            ));
        }
        offset = padded_end;
    }
    let data_size = data_size.ok_or_else(|| {
        asset_persistence_invalid("rendered system interaction WAV has no data chunk")
    })?;
    if !saw_format || data_size % usize::from(expected_block_align) != 0 {
        return Err(asset_persistence_invalid(
            "rendered system interaction WAV data is not frame aligned",
        ));
    }
    u64::try_from(data_size / usize::from(expected_block_align)).map_err(|_| {
        asset_persistence_invalid("rendered system interaction frame count overflowed")
    })
}

fn deterministic_document_uuid(value: &str, namespace: &str) -> String {
    let mut hash = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128;
    for byte in namespace.bytes().chain(value.bytes()) {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b_u128);
    }
    let mut bytes = hash.to_be_bytes();
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

fn system_interaction_timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = i64::try_from(duration.as_secs()).unwrap_or(i64::MAX);
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    let hour = seconds_of_day / 3_600;
    let minute = seconds_of_day % 3_600 / 60;
    let second = seconds_of_day % 60;
    format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z",
        duration.subsec_millis()
    )
}

fn decode_event_qualification_registry(
    json: &str,
) -> Result<SystemInteractionEventQualificationRegistryV1, SystemInteractionTemplateError> {
    let registry: SystemInteractionEventQualificationRegistryV1 = serde_json::from_str(json)
        .map_err(|error| {
            event_qualification_invalid(format!("event qualification registry is invalid: {error}"))
        })?;
    if registry.schema_version != "1.0.0"
        || registry.registry_id != "system-interaction-event-qualification-registry-v1"
        || registry.machine_scores_can_promote
        || registry.qualification_granted_for_experimental_events
    {
        return Err(event_qualification_invalid(
            "event qualification registry authority flags are invalid",
        ));
    }
    let expected = [
        (
            "confirm",
            SystemInteractionEventQualificationStatus::ProductionReady,
            SystemInteractionEventQualificationReason::Batch16HumanApproved,
        ),
        (
            "error",
            SystemInteractionEventQualificationStatus::ProductionReady,
            SystemInteractionEventQualificationReason::Batch16HumanApproved,
        ),
        (
            "warning",
            SystemInteractionEventQualificationStatus::ProductionReady,
            SystemInteractionEventQualificationReason::Batch16HumanApproved,
        ),
        (
            "notification",
            SystemInteractionEventQualificationStatus::ProductionRevalidationBlocked,
            SystemInteractionEventQualificationReason::HumanTimbreComfortBelowThreshold,
        ),
        (
            "hover",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "select",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::HumanSemanticUnstable,
        ),
        (
            "toggle_on",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "toggle_off",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "panel_open",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "panel_close",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "progress_tick",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "delete_commit",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "denied",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
        (
            "achievement",
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified,
            SystemInteractionEventQualificationReason::ExpandedEventNotPromoted,
        ),
    ];
    if registry.events.len() != expected.len()
        || !registry
            .events
            .iter()
            .zip(expected)
            .all(|(actual, expected)| {
                actual.event_id == expected.0
                    && actual.status == expected.1
                    && actual.reason == expected.2
            })
    {
        return Err(event_qualification_invalid(
            "event qualification registry order or disposition is invalid",
        ));
    }
    Ok(registry)
}

fn decode_event_style_override_registry(
    json: &str,
) -> Result<SystemInteractionEventStyleOverrideRegistryV1, SystemInteractionTemplateError> {
    let registry: SystemInteractionEventStyleOverrideRegistryV1 = serde_json::from_str(json)
        .map_err(|error| {
            event_qualification_invalid(format!(
                "event style override registry is invalid: {error}"
            ))
        })?;
    if registry.schema_version != "1.0.0"
        || registry.registry_id != "system-interaction-event-style-override-v1"
        || registry.machine_scores_can_promote
        || registry.qualification_granted_for_unlisted_cells
        || registry.overrides.len() != 1
    {
        return Err(event_qualification_invalid(
            "event style override authority flags are invalid",
        ));
    }
    let record = &registry.overrides[0];
    if record.event_id != "notification"
        || record.style_id != "neutral_clear--balanced"
        || record.status != SystemInteractionEventQualificationStatus::ProductionReady
        || record.renderer_version != "notification-crisp-dsp-v1.1"
        || record.reviewed_candidate_sha256
            != "7d9fb7cab0038c4bd246636adea028393e5c1c2ed90fc6d417ff5d6869250d4b"
        || record.human_response_sha256
            != "7fcb6a5f658dcab89b3a5eaf4db948979e6e11cb104f443bce48de082ea74e95"
        || record.gain_db_milli != 1_500
    {
        return Err(event_qualification_invalid(
            "event style override identity or disposition is invalid",
        ));
    }
    Ok(registry)
}

fn decode_event_style_expansion_registry(
    json: &str,
) -> Result<SystemInteractionEventStyleExpansionRegistryV1, SystemInteractionTemplateError> {
    let registry: SystemInteractionEventStyleExpansionRegistryV1 = serde_json::from_str(json)
        .map_err(|error| {
            event_qualification_invalid(format!(
                "event style expansion registry is invalid: {error}"
            ))
        })?;
    if registry.schema_version != "1.0.0"
        || registry.registry_id != "system-interaction-event-style-expansion-v1"
        || registry.machine_scores_can_promote
        || registry.qualification_granted_for_unlisted_cells
        || registry.cells.len() != 3
    {
        return Err(event_qualification_invalid(
            "event style expansion authority flags are invalid",
        ));
    }
    let expected = [
        (
            "toggle_on",
            "8ee8be902aeadb7ef9cd85741907dbd2f9120f3b3f6a8b674034555b7af10d6e",
        ),
        (
            "toggle_off",
            "1537ae91c5a2295a0cb4f885e70a6e37d247d3081804d5d9673b2e598698c6e4",
        ),
        (
            "panel_open",
            "bdf8dfec326010434d2406d7e73d5ec165d76f5b5d0728c0aa6973a274f95a32",
        ),
    ];
    if !registry.cells.iter().zip(expected).all(|(cell, expected)| {
        cell.event_id == expected.0
            && cell.style_id == "neutral_clear--balanced"
            && cell.status == SystemInteractionEventQualificationStatus::ProductionReady
            && cell.renderer_version == "system-interaction-material-dsp-v1"
            && cell.reviewed_candidate_sha256 == expected.1
            && cell.human_response_sha256
                == "c17f4e8a8e52688e036c24a538f65c3d76b8efb3c94746059e95a9c284f8007a"
    }) {
        return Err(event_qualification_invalid(
            "event style expansion identity or disposition is invalid",
        ));
    }
    Ok(registry)
}

fn decode_reviewed_anchor_expansion_registry(
    json: &str,
) -> Result<SystemInteractionReviewedAnchorExpansionRegistryV1, SystemInteractionTemplateError> {
    let registry: SystemInteractionReviewedAnchorExpansionRegistryV1 = serde_json::from_str(json)
        .map_err(|error| {
        event_qualification_invalid(format!(
            "reviewed anchor expansion registry is invalid: {error}"
        ))
    })?;
    if registry.schema_version != "1.0.0"
        || registry.registry_id != "system-interaction-reviewed-anchor-expansion-v1"
        || registry.machine_scores_can_promote
        || registry.qualification_granted_for_unlisted_cells
        || registry.cells.len() != 7
    {
        return Err(event_qualification_invalid(
            "reviewed anchor expansion authority flags are invalid",
        ));
    }
    let expected = [
        (
            "hover",
            "system-interaction-non-regression-dsp-v3",
            "7fa68ef164a8d74bb4c323824a43c06b2075ea6d4a28f77186d13d8035223080",
            "5ca4be1230766bc7b0c30f78ff329d180504be3c39304f35fbe0b8137975d864",
        ),
        (
            "progress_increment",
            "system-interaction-non-regression-dsp-v3",
            "778cefb3d4efb6e95b254bda9b5c9d8ebced3afa49fe6bffea73b32868ad9d88",
            "5ca4be1230766bc7b0c30f78ff329d180504be3c39304f35fbe0b8137975d864",
        ),
        (
            "workflow_step_advanced",
            "system-interaction-non-regression-dsp-v3",
            "72e3a374202c662660051b36dcd0c036d4a9df6a10ec4a1fbce4a2165a35fddb",
            "5ca4be1230766bc7b0c30f78ff329d180504be3c39304f35fbe0b8137975d864",
        ),
        (
            "delete_commit",
            "system-interaction-renderer-v2",
            "4c9db776954138a893d9d3a7dbc13c8f75641bb5dd516f9d2541b43dd950fcae",
            "e1d73c6622ddd300cb2679eaab3f09e404b731d88ddf639d16c00cb714001a17",
        ),
        (
            "panel_close",
            "system-interaction-renderer-v2",
            "61132a5f03a0264a4fa57ca8e76c906e4ea4b5273cdb55cb0c01cf3043fed1eb",
            "e1d73c6622ddd300cb2679eaab3f09e404b731d88ddf639d16c00cb714001a17",
        ),
        (
            "denied",
            "system-interaction-event-grammar-renderer-v1",
            "1378ad230182849112b264dabf3a98eff9c530efd41843f908fcb242e4719c20",
            "31a9884d5cbd9c5eeb72faacd239d51e28f0dd9477b170c4bfa709c1c82e7234",
        ),
        (
            "achievement",
            "system-interaction-event-grammar-renderer-v1",
            "448f1e3334ee2c6ca837b633ee93d418e089c6f197e89ca97fb7d59fef43b047",
            "31a9884d5cbd9c5eeb72faacd239d51e28f0dd9477b170c4bfa709c1c82e7234",
        ),
    ];
    if !registry.cells.iter().zip(expected).all(|(cell, expected)| {
        cell.event_id == expected.0
            && cell.style_id == "neutral_clear--balanced"
            && cell.status == SystemInteractionEventQualificationStatus::ProductionReady
            && cell.renderer_version == expected.1
            && cell.reviewed_candidate_sha256 == expected.2
            && cell.human_response_sha256 == expected.3
    }) {
        return Err(event_qualification_invalid(
            "reviewed anchor expansion identity or disposition is invalid",
        ));
    }
    Ok(registry)
}

fn decode_cross_style_semantic_scope(
    json: &str,
) -> Result<SystemInteractionCrossStyleSemanticScopeV1, SystemInteractionTemplateError> {
    let scope: SystemInteractionCrossStyleSemanticScopeV1 =
        serde_json::from_str(json).map_err(|error| {
            event_qualification_invalid(format!("cross-style semantic scope is invalid: {error}"))
        })?;
    if scope.schema_version != "1.0.0"
        || scope.scope_id != "system-interaction-cross-style-semantic-scope-v1"
        || scope.source_registry_payload_sha256 != SYSTEM_INTERACTION_REGISTRY_SHA256
        || scope.batch16_confirm_archetype_human_observation_file_sha256
            != "2d0376a3ff34c6bcfe914f89cec87750c2e45bfae4b3ebe45ca064c06d73a2cd"
        || scope.batch28_neutral_event_human_response_file_sha256
            != "d65f7ca8f6f879ae9f6cc5ac4e289414f01be505fca861d8579615d53625dfa3"
        || scope.batch33_warning_package_rejection_file_sha256
            != "c75456b0f568e156d9e1bd412a6f967fd529c0b88f2680a41c7d25d655888c07"
        || scope.batch37_warning_human_response_file_sha256
            != "36261fb7483b03db8c533ef57f4bdb8ee35cd2bdffa49fe7deea7f56b0960d0e"
        || scope.batch37_warning_human_analysis_file_sha256
            != "6fd2e6cb2d3adca020657ba569ae7d2ebe89c3f3feb2a6f2b59276df28d349c1"
        || scope.batch37_warning_reviewed_candidate_sha256
            != "ddad4b42a74822622f12bfd96218d40ad175a23d17babe9c7734d247790f3038"
        || scope.qualified_core_cell_count != 18
        || scope.qualified_total_cell_count != 30
        || scope.machine_scores_can_promote
        || scope.unlisted_core_cells_qualified
        || scope.core_events.len() != 3
    {
        return Err(event_qualification_invalid(
            "cross-style semantic scope authority or denominator is invalid",
        ));
    }
    let all_styles = Archetype::ALL
        .iter()
        .map(|archetype| archetype.style_id())
        .collect::<Vec<_>>();
    let expected = [
        (
            "confirm",
            all_styles,
            "batch16_confirm_archetype_human_calibration",
        ),
        (
            "error",
            vec!["neutral_clear--balanced"],
            "batch28_neutral_only_human_semantic_approval",
        ),
        (
            "warning",
            vec!["neutral_clear--balanced"],
            "batch37_neutral_warning_human_approval",
        ),
    ];
    if !scope
        .core_events
        .iter()
        .zip(expected)
        .all(|(actual, expected)| {
            actual.event_id == expected.0
                && actual
                    .allowed_style_ids
                    .iter()
                    .map(String::as_str)
                    .eq(expected.1)
                && actual.reason == expected.2
        })
    {
        return Err(event_qualification_invalid(
            "cross-style semantic scope cells are invalid",
        ));
    }
    Ok(scope)
}

fn decode_production_cell_registry(
    json: &str,
) -> Result<SystemInteractionProductionCellRegistryV1, SystemInteractionTemplateError> {
    let registry: SystemInteractionProductionCellRegistryV1 =
        serde_json::from_str(json).map_err(|error| {
            event_qualification_invalid(format!("production cell registry is invalid: {error}"))
        })?;
    if registry.schema_version != "2.0.0"
        || registry.registry_id != "system-interaction-production-cell-registry-v2"
        || registry.revision_number == 0
        || !valid_lower_sha256(&registry.previous_registry_sha256)
        || registry.event_score_contract_for_new_cells
            != crate::SYSTEM_INTERACTION_EVENT_SCORE_CONTRACT
        || registry.cells.len() != 30
        || registry.legacy_exact_cell_count + registry.event_score_cell_count
            != registry.cells.len()
        || !registry.new_cells_require_event_score
        || registry.machine_scores_can_promote
        || registry.automatic_apply_allowed
        || registry.qualification_granted_for_unlisted_cells
    {
        return Err(event_qualification_invalid(
            "production cell registry identity or promotion boundary drifted",
        ));
    }
    let mut identities = HashSet::new();
    let mut legacy_exact_cell_count = 0_usize;
    let mut event_score_cell_count = 0_usize;
    for cell in &registry.cells {
        let event_id = SystemInteractionEventId::ALL
            .iter()
            .copied()
            .find(|event_id| event_id.as_str() == cell.event_id)
            .ok_or_else(|| event_qualification_invalid("production cell event is unknown"))?;
        let archetype = Archetype::from_style_id(&cell.style_id)?;
        if !identities.insert((event_id, archetype))
            || !valid_lower_sha256(&cell.production_wav_sha256)
            || !valid_lower_sha256(&cell.human_evidence_sha256)
        {
            return Err(event_qualification_invalid(
                "production cell identity, renderer, or evidence is invalid",
            ));
        }
        match cell.binding_kind {
            SystemInteractionProductionBindingKind::LegacyExactHumanAudio => {
                legacy_exact_cell_count += 1;
                if cell.event_score_sha256.is_some()
                    || cell.reviewed_lineage.is_some()
                    || cell.renderer_family_id != renderer_family_for(event_id, archetype).as_str()
                {
                    return Err(event_qualification_invalid(
                        "legacy exact cell cannot claim an event-score binding",
                    ));
                }
            }
            SystemInteractionProductionBindingKind::EventScoreV1 => {
                event_score_cell_count += 1;
                let Some(lineage) = cell.reviewed_lineage.as_ref() else {
                    return Err(event_qualification_invalid(
                        "event-score production cell lacks reviewed lineage",
                    ));
                };
                if cell.renderer_family_id != "score-driven-v1"
                    || cell
                    .event_score_sha256
                    .as_deref()
                    .is_none_or(|value| !valid_lower_sha256(value))
                    || super::system_interaction_candidate_review::validate_system_interaction_reviewed_candidate_lineage_identity(lineage).is_err()
                    || lineage.production_target.event_id != event_id
                    || lineage.production_target.style_id != cell.style_id
                    || lineage.media_sha256 != cell.production_wav_sha256
                    || Some(lineage.candidate_score_sha256.as_str())
                        != cell.event_score_sha256.as_deref()
                    || lineage.human_review_sha256 != cell.human_evidence_sha256
                {
                    return Err(event_qualification_invalid(
                        "event-score production cell lacks a valid score binding",
                    ));
                }
            }
        }
    }
    if legacy_exact_cell_count != registry.legacy_exact_cell_count
        || event_score_cell_count != registry.event_score_cell_count
    {
        return Err(event_qualification_invalid(
            "production cell registry binding counts are untruthful",
        ));
    }
    Ok(registry)
}

fn production_cell_binding(
    event_id: SystemInteractionEventId,
    style_id: &str,
) -> Result<SystemInteractionProductionCellV1, SystemInteractionTemplateError> {
    if sha256_hex(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON.as_bytes())
        != SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256
    {
        return Err(event_qualification_invalid(
            "production cell registry source SHA-256 drifted",
        ));
    }
    decode_production_cell_registry(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON)?
        .cells
        .into_iter()
        .find(|cell| cell.event_id == event_id.as_str() && cell.style_id == style_id)
        .ok_or_else(|| {
            SystemInteractionTemplateError::new(
                SystemInteractionTemplateErrorCode::DescriptionUnsupported,
                "event and style cell has no exact production audio binding",
            )
        })
}

/// Returns the exact checked-in production cell currently bound to one public target.
///
/// # Errors
///
/// Returns an error when the registry source, schema, target style, or exact cell is invalid.
pub fn current_system_interaction_production_cell(
    event_id: SystemInteractionEventId,
    style_id: &str,
) -> Result<SystemInteractionProductionCellSnapshotV1, SystemInteractionTemplateError> {
    let cell = production_cell_binding(event_id, style_id)?;
    Ok(SystemInteractionProductionCellSnapshotV1 {
        event_id,
        style_id: cell.style_id,
        renderer_family_id: cell.renderer_family_id,
        production_wav_sha256: cell.production_wav_sha256,
        human_evidence_sha256: cell.human_evidence_sha256,
        binding_kind: cell.binding_kind,
        event_score_sha256: cell.event_score_sha256,
    })
}

/// Compiles one reviewed exact-cell replacement into the next registry JSON revision.
///
/// This pure function never writes or activates the result. Production authority changes only
/// after the returned JSON is reviewed, checked in, its source hash is frozen in Rust, and the
/// full runtime test matrix passes.
///
/// # Errors
///
/// Returns an error for a stale/forged proposal, current-cell drift, duplicate target, overflow,
/// or an invalid compiled registry.
pub fn compile_system_interaction_production_registry_revision(
    proposal: &crate::SystemInteractionProductionRegistryRevisionProposalV1,
) -> Result<String, SystemInteractionTemplateError> {
    proposal
        .validate_identity()
        .map_err(|source| event_qualification_invalid(source.to_string()))?;
    if proposal.base_registry_sha256 != SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256 {
        return Err(event_qualification_invalid(
            "production revision proposal is based on a stale registry",
        ));
    }
    let mut registry =
        decode_production_cell_registry(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON)?;
    let cell = registry
        .cells
        .iter_mut()
        .find(|cell| {
            cell.event_id == proposal.target.event_id.as_str()
                && cell.style_id == proposal.target.style_id
        })
        .ok_or_else(|| event_qualification_invalid("production revision target is unlisted"))?;
    let current = SystemInteractionProductionCellSnapshotV1 {
        event_id: proposal.target.event_id,
        style_id: cell.style_id.clone(),
        renderer_family_id: cell.renderer_family_id.clone(),
        production_wav_sha256: cell.production_wav_sha256.clone(),
        human_evidence_sha256: cell.human_evidence_sha256.clone(),
        binding_kind: cell.binding_kind,
        event_score_sha256: cell.event_score_sha256.clone(),
    };
    if current != proposal.current_cell {
        return Err(event_qualification_invalid(
            "production revision target drifted from its expected current cell",
        ));
    }
    cell.renderer_family_id = "score-driven-v1".to_owned();
    cell.production_wav_sha256 = proposal.reviewed_lineage.media_sha256.clone();
    cell.human_evidence_sha256 = proposal.reviewed_lineage.human_review_sha256.clone();
    cell.binding_kind = SystemInteractionProductionBindingKind::EventScoreV1;
    cell.event_score_sha256 = Some(proposal.reviewed_lineage.candidate_score_sha256.clone());
    cell.reviewed_lineage = Some(proposal.reviewed_lineage.clone());
    registry.revision_number = registry
        .revision_number
        .checked_add(1)
        .ok_or_else(|| event_qualification_invalid("production registry revision overflowed"))?;
    registry.previous_registry_sha256 =
        SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256.to_owned();
    registry.legacy_exact_cell_count = registry
        .cells
        .iter()
        .filter(|cell| {
            cell.binding_kind == SystemInteractionProductionBindingKind::LegacyExactHumanAudio
        })
        .count();
    registry.event_score_cell_count = registry.cells.len() - registry.legacy_exact_cell_count;
    let json = format!(
        "{}\n",
        serde_json::to_string_pretty(&registry).map_err(|source| {
            event_qualification_invalid(format!("serialize production registry revision: {source}"))
        })?
    );
    decode_production_cell_registry(&json)?;
    Ok(json)
}

#[cfg(test)]
pub(crate) fn render_system_interaction_score_cell_from_registry_json(
    json: &str,
    target: &crate::SystemInteractionProductionCellTargetV1,
) -> Result<Vec<u8>, SystemInteractionTemplateError> {
    let registry = decode_production_cell_registry(json)?;
    let cell = registry
        .cells
        .iter()
        .find(|cell| cell.event_id == target.event_id.as_str() && cell.style_id == target.style_id)
        .ok_or_else(|| event_qualification_invalid("compiled score cell is absent"))?;
    if cell.binding_kind != SystemInteractionProductionBindingKind::EventScoreV1 {
        return Err(event_qualification_invalid(
            "compiled target is not an event-score cell",
        ));
    }
    render_score_bound_production_cell(cell)
}

fn valid_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn ensure_event_style_is_production_ready(
    event_id: SystemInteractionEventId,
    style_id: &str,
) -> Result<(), SystemInteractionTemplateError> {
    let sound_expression =
        decode_sound_expression_authority(SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_JSON)?;
    if sound_expression.anchors.iter().any(|anchor| {
        anchor.event_id == event_id.as_str()
            && anchor.style_id == style_id
            && anchor.status == SystemInteractionEventQualificationStatus::ProductionReady
    }) {
        return Ok(());
    }
    let registry =
        decode_event_qualification_registry(SYSTEM_INTERACTION_EVENT_QUALIFICATION_JSON)?;
    let overrides =
        decode_event_style_override_registry(SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_JSON)?;
    if overrides.overrides.iter().any(|override_record| {
        override_record.event_id == event_id.as_str()
            && override_record.style_id == style_id
            && override_record.status == SystemInteractionEventQualificationStatus::ProductionReady
    }) {
        return Ok(());
    }
    let expansion =
        decode_event_style_expansion_registry(SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_JSON)?;
    if expansion.cells.iter().any(|cell| {
        cell.event_id == event_id.as_str()
            && cell.style_id == style_id
            && cell.status == SystemInteractionEventQualificationStatus::ProductionReady
    }) {
        return Ok(());
    }
    let reviewed_anchors = decode_reviewed_anchor_expansion_registry(
        SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_JSON,
    )?;
    if reviewed_anchors.cells.iter().any(|cell| {
        cell.event_id == event_id.as_str()
            && cell.style_id == style_id
            && cell.status == SystemInteractionEventQualificationStatus::ProductionReady
    }) {
        return Ok(());
    }
    if registry.events.iter().any(|record| {
        record.event_id == event_id.as_str()
            && record.status == SystemInteractionEventQualificationStatus::ProductionReady
    }) {
        let scope =
            decode_cross_style_semantic_scope(SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_JSON)?;
        if scope.core_events.iter().any(|record| {
            record.event_id == event_id.as_str()
                && record
                    .allowed_style_ids
                    .iter()
                    .any(|value| value == style_id)
        }) {
            return Ok(());
        }
    }
    Err(SystemInteractionTemplateError::new(
        SystemInteractionTemplateErrorCode::DescriptionUnsupported,
        "event and style cell is not production qualified",
    ))
}

fn decode_sound_expression_authority(
    json: &str,
) -> Result<SystemInteractionSoundExpressionAuthorityV1, SystemInteractionTemplateError> {
    let authority: SystemInteractionSoundExpressionAuthorityV1 = serde_json::from_str(json)
        .map_err(|error| {
            event_qualification_invalid(format!("sound expression authority is invalid: {error}"))
        })?;
    let expected_retired = [
        "broadband_contact_plus_modal_body",
        "generic_click_plus_body",
        "material_foley_hybrid",
        "pressed_release_curve",
    ];
    if authority.schema_version != "1.0.0"
        || authority.authority_id != "system-interaction-sound-expression-authority-v1"
        || authority.ai_role != "classification_only"
        || authority.production_synthesis_policy != "qualified_anchor_only"
        || authority.new_mapping_max_candidate_count != 3
        || authority.same_hypothesis_extension_allowed
        || !authority.human_review_required_for_new_mapping
        || authority.generalization_from_exact_anchor_allowed
        || authority.machine_scores_can_promote
        || authority.qualification_granted_for_unlisted_cells
        || authority.anchors.len() != 1
        || !authority
            .retired_select_architectures
            .iter()
            .map(String::as_str)
            .eq(expected_retired)
    {
        return Err(event_qualification_invalid(
            "sound expression authority flags or retired architectures are invalid",
        ));
    }
    let anchor = &authority.anchors[0];
    if anchor.event_id != "select"
        || anchor.style_id != "neutral_clear--balanced"
        || anchor.status != SystemInteractionEventQualificationStatus::ProductionReady
        || anchor.renderer_version != "select-designed-earcon-dsp-v1"
        || anchor.reviewed_candidate_sha256
            != "81d185083ca248848a74e1d7412e5e822a2882ddef9418de721f551a4d635d1f"
        || anchor.human_response_sha256
            != "b4fc746b301aec68b783b3814142d3a180e636e8701cd4aa7a34ba6ca9602007"
        || anchor.human_analysis_sha256
            != "58f235a96398bc6dd05420969b89ce644829c72fa9953b66d7c11fdc2f05dfe6"
        || anchor.architecture != "rounded_upward_focus"
        || anchor.generalization_proven
    {
        return Err(event_qualification_invalid(
            "sound expression anchor identity or disposition is invalid",
        ));
    }
    Ok(authority)
}

fn decode_sonic_family_authority(
    json: &str,
) -> Result<SystemInteractionSonicFamilyAuthorityV1, SystemInteractionTemplateError> {
    let authority: SystemInteractionSonicFamilyAuthorityV1 =
        serde_json::from_str(json).map_err(|error| {
            event_qualification_invalid(format!("sonic family authority is invalid: {error}"))
        })?;
    let expected_shared_dimensions = [
        "source_material_family",
        "transient_surface",
        "envelope_family",
        "spatial_depth",
        "tail_character",
    ];
    let expected_event_dimensions = [
        "action_count",
        "action_timing",
        "pitch_direction",
        "duration",
        "intensity_hierarchy",
    ];
    let expected_prohibited_shortcuts = [
        "style_label_only",
        "pitch_gain_eq_only",
        "untracked_renderer_family_mixing",
        "rewrite_frozen_event_structure",
        "machine_promotion",
        "unbounded_human_candidate_extension",
    ];
    let expected_frozen_events = [
        "toggle_on",
        "toggle_off",
        "panel_open",
        "panel_close",
        "hover",
        "progress_increment",
        "workflow_step_advanced",
        "delete_commit",
        "denied",
        "achievement",
    ];
    let expected_renderer_events = [
        SystemInteractionEventId::Confirm,
        SystemInteractionEventId::Error,
        SystemInteractionEventId::Warning,
        SystemInteractionEventId::Notification,
        SystemInteractionEventId::ToggleOn,
        SystemInteractionEventId::ToggleOff,
        SystemInteractionEventId::PanelOpen,
        SystemInteractionEventId::Hover,
        SystemInteractionEventId::Select,
        SystemInteractionEventId::ProgressIncrement,
        SystemInteractionEventId::WorkflowStepAdvanced,
        SystemInteractionEventId::DeleteCommit,
        SystemInteractionEventId::PanelClose,
        SystemInteractionEventId::Denied,
        SystemInteractionEventId::Achievement,
    ];
    if authority.schema_version != "1.0.0"
        || authority.authority_id != "system-interaction-sonic-family-authority-v1"
        || authority.scope_style_id != "neutral_clear--balanced"
        || authority.batch42_manifest_sha256
            != "837b9199a3df13e9a44c48ea825e1b6883e29d22e417ef095161c38daf005d09"
        || authority.batch42_human_response_sha256
            != "9b2bec7c32af7326777b5ed3af0d4440f6c0a4e35030d0283f9c60ab70f2469b"
        || authority.batch42_automatic_analysis_sha256
            != "e695257a56f0ba1a5531839e1221b0088481de231d982177850423dd978d1c1d"
        || !authority.individual_event_semantics_granted
        || authority.suite_style_standard_granted
        || authority.machine_metrics_can_grant_suite_style
        || authority.anchor_selection_status != "human_selection_required"
        || !authority
            .required_shared_dimensions
            .iter()
            .map(String::as_str)
            .eq(expected_shared_dimensions)
        || !authority
            .allowed_event_specific_dimensions
            .iter()
            .map(String::as_str)
            .eq(expected_event_dimensions)
        || !authority
            .prohibited_shortcuts
            .iter()
            .map(String::as_str)
            .eq(expected_prohibited_shortcuts)
        || authority.candidate_protocol.family_variants_per_round != 2
        || authority
            .candidate_protocol
            .same_hypothesis_extension_allowed
        || !authority
            .candidate_protocol
            .automatic_family_audit_required_before_human_review
        || !authority
            .candidate_protocol
            .human_review_required_for_suite_grant
        || !authority
            .frozen_batch42_event_structures
            .iter()
            .map(String::as_str)
            .eq(expected_frozen_events)
        || authority.current_renderer_families.len() != expected_renderer_events.len()
        || !authority
            .current_renderer_families
            .iter()
            .zip(expected_renderer_events)
            .all(|(record, event_id)| {
                record.event_id == event_id.as_str()
                    && record.renderer_family_id
                        == renderer_family_for(event_id, Archetype::NeutralClear).as_str()
            })
        || authority.qualification_granted_for_unlisted_events
    {
        return Err(event_qualification_invalid(
            "sonic family evidence, policy, or renderer mapping is invalid",
        ));
    }
    Ok(authority)
}

fn validate_request_identity(
    request: &SystemInteractionTemplateRequestV1,
) -> Result<(), SystemInteractionTemplateError> {
    if request.schema_version != "1.0.0" {
        return Err(invalid("schema_version must be 1.0.0"));
    }
    let value = request.request_id.as_bytes();
    if value.is_empty()
        || value.len() > 128
        || !value[0].is_ascii_lowercase()
        || !value
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(byte))
    {
        return Err(invalid("request_id must be a safe lowercase token"));
    }
    Ok(())
}

fn validate_description(value: &str) -> Result<(), SystemInteractionTemplateError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > 1_000
        || value.chars().any(char::is_control)
        || [
            "http://", "https://", "../", "..\\", "`", "$", ";", "|", "<", ">",
        ]
        .iter()
        .any(|token| value.to_lowercase().contains(token))
        || trimmed.starts_with('/')
        || trimmed.starts_with("\\\\")
        || (trimmed.len() >= 3
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':'
            && matches!(trimmed.as_bytes()[2], b'/' | b'\\'))
    {
        return Err(invalid("custom description is empty, unsafe, or too long"));
    }
    Ok(())
}

fn resolve_event(
    description: &str,
) -> Result<SystemInteractionEventId, SystemInteractionTemplateError> {
    let lower = description.to_lowercase();
    let candidates = [
        (
            SystemInteractionEventId::Confirm,
            ["确认", "成功", "完成", "confirm", "success"].as_slice(),
        ),
        (
            SystemInteractionEventId::Error,
            ["错误", "失败", "禁止", "error", "failed"].as_slice(),
        ),
        (
            SystemInteractionEventId::Warning,
            ["警告", "警报", "风险", "warning", "alert"].as_slice(),
        ),
        (
            SystemInteractionEventId::Notification,
            ["通知", "消息", "提醒", "notification", "message"].as_slice(),
        ),
        (
            SystemInteractionEventId::ToggleOn,
            ["开关开启", "开启开关", "toggle on", "enable switch"].as_slice(),
        ),
        (
            SystemInteractionEventId::ToggleOff,
            ["开关关闭", "关闭开关", "toggle off", "disable switch"].as_slice(),
        ),
        (
            SystemInteractionEventId::PanelOpen,
            ["面板打开", "打开面板", "panel open", "open panel"].as_slice(),
        ),
        (
            SystemInteractionEventId::Hover,
            ["悬停", "鼠标经过", "hover", "pointer over"].as_slice(),
        ),
        (
            SystemInteractionEventId::Select,
            ["按下选择", "选择条目", "select item", "selection press"].as_slice(),
        ),
        (
            SystemInteractionEventId::ProgressIncrement,
            [
                "进度增加",
                "进度步进",
                "progress increment",
                "progress step",
            ]
            .as_slice(),
        ),
        (
            SystemInteractionEventId::WorkflowStepAdvanced,
            [
                "流程下一步",
                "进入下一步骤",
                "workflow next step",
                "step advanced",
            ]
            .as_slice(),
        ),
        (
            SystemInteractionEventId::DeleteCommit,
            ["删除已执行", "对象已删除", "delete commit", "item deleted"].as_slice(),
        ),
        (
            SystemInteractionEventId::PanelClose,
            ["面板关闭", "关闭面板", "panel close", "close panel"].as_slice(),
        ),
        (
            SystemInteractionEventId::Denied,
            ["操作被拒", "拒绝操作", "access denied", "operation denied"].as_slice(),
        ),
        (
            SystemInteractionEventId::Achievement,
            ["成就解锁", "奖励解锁", "achievement", "reward unlocked"].as_slice(),
        ),
    ];
    let matches = candidates
        .iter()
        .filter(|(_, terms)| terms.iter().any(|term| lower.contains(term)))
        .map(|(identity, _)| *identity)
        .collect::<HashSet<_>>();
    match matches.len() {
        1 => Ok(*matches.iter().next().expect("one event match")),
        0 => Err(SystemInteractionTemplateError::new(
            SystemInteractionTemplateErrorCode::DescriptionUnsupported,
            "custom description must identify a production-qualified system interaction event",
        )),
        _ => Err(SystemInteractionTemplateError::new(
            SystemInteractionTemplateErrorCode::AmbiguousDescription,
            "custom description identifies multiple event semantics",
        )),
    }
}

fn resolve_archetype(description: &str) -> Result<Archetype, SystemInteractionTemplateError> {
    let lower = description.to_lowercase();
    let matches = Archetype::ALL
        .iter()
        .copied()
        .filter(|archetype| archetype.terms().iter().any(|term| lower.contains(term)))
        .collect::<HashSet<_>>();
    match matches.len() {
        1 => Ok(*matches.iter().next().expect("one archetype match")),
        0 => Ok(Archetype::NeutralClear),
        _ => Err(SystemInteractionTemplateError::new(
            SystemInteractionTemplateErrorCode::AmbiguousDescription,
            "custom description identifies multiple style archetypes",
        )),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Archetype {
    NeutralClear,
    SoftRound,
    CrystalTech,
    MechanicalTactile,
    RetroPixel,
    PlayfulBubble,
    DarkCinematic,
    LuxuryGlass,
    WarmAnalog,
    MinimalZen,
    ArcadePunch,
    HolographicAir,
    IndustrialRugged,
    FantasyRune,
    BioOrganic,
    CyberGlitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemInteractionRendererFamily {
    GenericV1,
    ReviewedWarningNeutral,
    NotificationCrispNeutral,
    MaterialNeutral,
    NonRegressionNeutral,
    ReviewedSelectNeutral,
    TemplateV2,
}

impl SystemInteractionRendererFamily {
    const fn as_str(self) -> &'static str {
        match self {
            Self::GenericV1 => "generic-v1",
            Self::ReviewedWarningNeutral => "reviewed-warning-neutral-v1",
            Self::NotificationCrispNeutral => "notification-crisp-neutral-v1",
            Self::MaterialNeutral => "material-neutral-v1",
            Self::NonRegressionNeutral => "non-regression-neutral-v1",
            Self::ReviewedSelectNeutral => "select-designed-earcon-dsp-v1",
            Self::TemplateV2 => "system-interaction-template-v2",
        }
    }
}

const fn renderer_family_for(
    event_id: SystemInteractionEventId,
    archetype: Archetype,
) -> SystemInteractionRendererFamily {
    match (event_id, archetype) {
        (SystemInteractionEventId::Select, Archetype::NeutralClear) => {
            SystemInteractionRendererFamily::ReviewedSelectNeutral
        }
        (SystemInteractionEventId::Warning, Archetype::NeutralClear) => {
            SystemInteractionRendererFamily::ReviewedWarningNeutral
        }
        (SystemInteractionEventId::Notification, Archetype::NeutralClear) => {
            SystemInteractionRendererFamily::NotificationCrispNeutral
        }
        (
            SystemInteractionEventId::ToggleOn
            | SystemInteractionEventId::ToggleOff
            | SystemInteractionEventId::PanelOpen,
            Archetype::NeutralClear,
        ) => SystemInteractionRendererFamily::MaterialNeutral,
        (
            SystemInteractionEventId::Hover
            | SystemInteractionEventId::ProgressIncrement
            | SystemInteractionEventId::WorkflowStepAdvanced,
            Archetype::NeutralClear,
        ) => SystemInteractionRendererFamily::NonRegressionNeutral,
        (
            SystemInteractionEventId::DeleteCommit | SystemInteractionEventId::PanelClose,
            Archetype::NeutralClear,
        ) => SystemInteractionRendererFamily::TemplateV2,
        (_, _) => SystemInteractionRendererFamily::GenericV1,
    }
}

impl Archetype {
    const ALL: [Self; 16] = [
        Self::NeutralClear,
        Self::SoftRound,
        Self::CrystalTech,
        Self::MechanicalTactile,
        Self::RetroPixel,
        Self::PlayfulBubble,
        Self::DarkCinematic,
        Self::LuxuryGlass,
        Self::WarmAnalog,
        Self::MinimalZen,
        Self::ArcadePunch,
        Self::HolographicAir,
        Self::IndustrialRugged,
        Self::FantasyRune,
        Self::BioOrganic,
        Self::CyberGlitch,
    ];

    const fn style_id(self) -> &'static str {
        match self {
            Self::NeutralClear => "neutral_clear--balanced",
            Self::SoftRound => "soft_round--balanced",
            Self::CrystalTech => "crystal_tech--balanced",
            Self::MechanicalTactile => "mechanical_tactile--balanced",
            Self::RetroPixel => "retro_pixel--balanced",
            Self::PlayfulBubble => "playful_bubble--balanced",
            Self::DarkCinematic => "dark_cinematic--balanced",
            Self::LuxuryGlass => "luxury_glass--balanced",
            Self::WarmAnalog => "warm_analog--balanced",
            Self::MinimalZen => "minimal_zen--balanced",
            Self::ArcadePunch => "arcade_punch--balanced",
            Self::HolographicAir => "holographic_air--balanced",
            Self::IndustrialRugged => "industrial_rugged--balanced",
            Self::FantasyRune => "fantasy_rune--balanced",
            Self::BioOrganic => "bio_organic--balanced",
            Self::CyberGlitch => "cyber_glitch--balanced",
        }
    }

    fn from_style_id(value: &str) -> Result<Self, SystemInteractionTemplateError> {
        Self::ALL
            .iter()
            .copied()
            .find(|item| item.style_id() == value)
            .ok_or_else(|| {
                SystemInteractionTemplateError::new(
                    SystemInteractionTemplateErrorCode::UnsupportedStyle,
                    "style_id is not one of the 16 qualified balanced profiles",
                )
            })
    }

    const fn terms(self) -> &'static [&'static str] {
        match self {
            Self::NeutralClear => &["中性清晰", "中性", "neutral clear", "neutral"],
            Self::SoftRound => &["柔和圆润", "圆润", "柔和", "soft round"],
            Self::CrystalTech => &["科技晶亮", "晶体科技", "晶亮", "crystal tech", "crystal"],
            Self::MechanicalTactile => &["机械触感", "机械", "mechanical tactile", "mechanical"],
            Self::RetroPixel => &["复古像素", "像素", "retro pixel", "pixel"],
            Self::PlayfulBubble => &["活泼气泡", "气泡", "playful bubble", "playful"],
            Self::DarkCinematic => &["暗黑电影", "暗黑", "dark cinematic", "cinematic"],
            Self::LuxuryGlass => &["精致玻璃", "奢华玻璃", "luxury glass"],
            Self::WarmAnalog => &["温暖模拟", "模拟电路", "warm analog", "analog"],
            Self::MinimalZen => &["极简禅意", "极简", "禅意", "minimal zen", "zen"],
            Self::ArcadePunch => &["街机冲击", "街机", "arcade punch", "arcade"],
            Self::HolographicAir => &["全息空气", "全息", "holographic air", "holographic"],
            Self::IndustrialRugged => &["工业硬朗", "工业", "industrial rugged", "rugged"],
            Self::FantasyRune => &["幻想符文", "符文", "魔法", "fantasy rune", "fantasy"],
            Self::BioOrganic => &["生物有机", "有机生物", "bio organic", "organic"],
            Self::CyberGlitch => &["赛博故障", "赛博", "数据故障", "cyber glitch", "glitch"],
        }
    }

    const fn controls(self) -> StyleControls {
        match self {
            Self::NeutralClear => StyleControls::new(5, 105, 0, 0, 35, 80),
            Self::SoftRound => StyleControls::new(26, 210, 90, 140, 260, 60),
            Self::CrystalTech => StyleControls::new(3, 125, 470, 430, 145, 160),
            Self::MechanicalTactile => StyleControls::new(2, 135, 280, 120, 130, 330),
            Self::RetroPixel => StyleControls::new(1, 70, 390, 0, 45, 520),
            Self::PlayfulBubble => StyleControls::new(4, 155, 510, 320, 165, 130),
            Self::DarkCinematic => StyleControls::new(18, 285, 210, 520, 380, 480),
            Self::LuxuryGlass => StyleControls::new(6, 245, 240, 380, 300, 40),
            Self::WarmAnalog => StyleControls::new(11, 190, 330, 150, 215, 390),
            Self::MinimalZen => StyleControls::new(9, 145, 0, 55, 110, 0),
            Self::ArcadePunch => StyleControls::new(1, 80, 520, 260, 70, 610),
            Self::HolographicAir => StyleControls::new(14, 235, 640, 610, 350, 70),
            Self::IndustrialRugged => StyleControls::new(1, 125, 430, 470, 180, 690),
            Self::FantasyRune => StyleControls::new(12, 260, 360, 490, 340, 180),
            Self::BioOrganic => StyleControls::new(8, 205, 580, 270, 240, 260),
            Self::CyberGlitch => StyleControls::new(1, 95, 790, 680, 105, 730),
        }
    }
}

#[derive(Clone, Copy)]
struct StyleControls {
    attack_ms: u32,
    decay_ms: u32,
    modulation_milli: u32,
    width_milli: u32,
    tail_ms: u32,
    saturation_milli: u32,
}

impl StyleControls {
    const fn new(
        attack_ms: u32,
        decay_ms: u32,
        modulation_milli: u32,
        width_milli: u32,
        tail_ms: u32,
        saturation_milli: u32,
    ) -> Self {
        Self {
            attack_ms,
            decay_ms,
            modulation_milli,
            width_milli,
            tail_ms,
            saturation_milli,
        }
    }
}

#[derive(Clone, Copy)]
struct PulseSpec {
    start_ms: u32,
    duration_ms: u32,
    start_hz: f64,
    end_hz: f64,
    amplitude: f64,
}

#[derive(Clone, Copy)]
struct EventSpec {
    target_ms: u32,
    target_peak: f64,
    pulses: &'static [PulseSpec],
}

const CONFIRM: [PulseSpec; 2] = [
    PulseSpec {
        start_ms: 70,
        duration_ms: 180,
        start_hz: 523.25,
        end_hz: 523.25,
        amplitude: 1.0,
    },
    PulseSpec {
        start_ms: 300,
        duration_ms: 200,
        start_hz: 659.25,
        end_hz: 659.25,
        amplitude: 0.964_285_714,
    },
];
const ERROR: [PulseSpec; 2] = [
    PulseSpec {
        start_ms: 65,
        duration_ms: 175,
        start_hz: 440.0,
        end_hz: 392.0,
        amplitude: 0.991_071_429,
    },
    PulseSpec {
        start_ms: 300,
        duration_ms: 205,
        start_hz: 392.0,
        end_hz: 329.63,
        amplitude: 1.026_785_714,
    },
];
const WARNING: [PulseSpec; 3] = [
    PulseSpec {
        start_ms: 60,
        duration_ms: 140,
        start_hz: 349.23,
        end_hz: 329.63,
        amplitude: 0.928_571_429,
    },
    PulseSpec {
        start_ms: 295,
        duration_ms: 140,
        start_hz: 349.23,
        end_hz: 329.63,
        amplitude: 0.928_571_429,
    },
    PulseSpec {
        start_ms: 530,
        duration_ms: 165,
        start_hz: 349.23,
        end_hz: 293.66,
        amplitude: 0.982_142_857,
    },
];
const NOTIFICATION: [PulseSpec; 1] = [PulseSpec {
    start_ms: 75,
    duration_ms: 300,
    start_hz: 587.33,
    end_hz: 659.25,
    amplitude: 0.964_285_714,
}];
const DENIED: [PulseSpec; 2] = [
    PulseSpec {
        start_ms: 55,
        duration_ms: 140,
        start_hz: 277.18,
        end_hz: 261.63,
        amplitude: 620.0 / 560.0,
    },
    PulseSpec {
        start_ms: 300,
        duration_ms: 140,
        start_hz: 277.18,
        end_hz: 261.63,
        amplitude: 620.0 / 560.0,
    },
];
const ACHIEVEMENT: [PulseSpec; 4] = [
    PulseSpec {
        start_ms: 50,
        duration_ms: 180,
        start_hz: 523.25,
        end_hz: 523.25,
        amplitude: 420.0 / 560.0,
    },
    PulseSpec {
        start_ms: 280,
        duration_ms: 180,
        start_hz: 659.25,
        end_hz: 659.25,
        amplitude: 470.0 / 560.0,
    },
    PulseSpec {
        start_ms: 510,
        duration_ms: 210,
        start_hz: 783.99,
        end_hz: 783.99,
        amplitude: 520.0 / 560.0,
    },
    PulseSpec {
        start_ms: 780,
        duration_ms: 320,
        start_hz: 1_046.5,
        end_hz: 1_046.5,
        amplitude: 1.0,
    },
];

impl EventSpec {
    const fn from_id(value: SystemInteractionEventId) -> Self {
        match value {
            SystemInteractionEventId::Confirm => Self {
                target_ms: 900,
                target_peak: TARGET_PEAK,
                pulses: &CONFIRM,
            },
            SystemInteractionEventId::Error => Self {
                target_ms: 900,
                target_peak: TARGET_PEAK,
                pulses: &ERROR,
            },
            SystemInteractionEventId::Warning => Self {
                target_ms: 1_100,
                target_peak: TARGET_PEAK,
                pulses: &WARNING,
            },
            SystemInteractionEventId::Notification => Self {
                target_ms: 800,
                target_peak: TARGET_PEAK,
                pulses: &NOTIFICATION,
            },
            SystemInteractionEventId::ToggleOn | SystemInteractionEventId::ToggleOff => Self {
                target_ms: 420,
                target_peak: TARGET_PEAK,
                pulses: &NOTIFICATION,
            },
            SystemInteractionEventId::PanelOpen => Self {
                target_ms: 620,
                target_peak: TARGET_PEAK,
                pulses: &NOTIFICATION,
            },
            SystemInteractionEventId::Denied => Self {
                target_ms: 850,
                target_peak: 0.375_837_404_288_444_2,
                pulses: &DENIED,
            },
            SystemInteractionEventId::Achievement => Self {
                target_ms: 1_500,
                target_peak: TARGET_PEAK,
                pulses: &ACHIEVEMENT,
            },
            SystemInteractionEventId::Hover
            | SystemInteractionEventId::Select
            | SystemInteractionEventId::ProgressIncrement
            | SystemInteractionEventId::WorkflowStepAdvanced
            | SystemInteractionEventId::DeleteCommit
            | SystemInteractionEventId::PanelClose => Self {
                target_ms: 800,
                target_peak: TARGET_PEAK,
                pulses: &NOTIFICATION,
            },
        }
    }
}

fn render_reviewed_select_neutral() -> Vec<u8> {
    let frames = 260 * SAMPLE_RATE_HZ as usize / 1_000;
    let mut mono = vec![0.0_f64; frames];
    let start = 22 * SAMPLE_RATE_HZ as usize / 1_000;
    let length = 155 * SAMPLE_RATE_HZ as usize / 1_000;
    let mut phase = 0.0;
    let mut octave_phase = 0.0;
    for offset in 0..length {
        let position = offset as f64 / length as f64;
        let smooth = position * position * (3.0 - 2.0 * position);
        let frequency = 505.0 + 92.0 * smooth;
        phase += 2.0 * PI * frequency / f64::from(SAMPLE_RATE_HZ);
        octave_phase += 2.0 * PI * frequency * 2.0 / f64::from(SAMPLE_RATE_HZ);
        let attack = (position / 0.20).clamp(0.0, 1.0);
        let release = ((1.0 - position) / 0.42).clamp(0.0, 1.0);
        let window =
            ((0.5 - 0.5 * (PI * attack).cos()) * (0.5 - 0.5 * (PI * release).cos())).powf(1.15);
        mono[start + offset] += window * (phase.sin() + 0.055 * octave_phase.sin());
    }
    remove_mean(&mut mono);
    let peak = mono.iter().map(|value| value.abs()).fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(-11.0 / 20.0) / peak;
    for sample in &mut mono {
        *sample *= gain;
    }
    apply_edge_fade(&mut mono, 3);
    encode_pcm24_stereo_wav(&mono, &mono)
}

fn render_reviewed_warning_neutral() -> (Vec<f64>, Vec<f64>) {
    let frames = 940 * SAMPLE_RATE_HZ as usize / 1_000;
    let mut mono = vec![0.0_f64; frames];
    let onsets = [30, 150, 300, 420, 570, 690];
    let durations = [86, 104, 86, 104, 86, 135];
    let bases = [820.0, 610.0, 820.0, 610.0, 820.0, 585.0];
    for index in 0..onsets.len() {
        add_reviewed_warning_gated_dyad(
            &mut mono,
            onsets[index],
            durations[index],
            bases[index],
            bases[index] * 16.0 / 15.0,
            0.75 + index as f64 * 0.04,
        );
    }
    remove_mean(&mut mono);
    let peak = mono.iter().map(|value| value.abs()).fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(-10.0 / 20.0) / peak;
    for sample in &mut mono {
        *sample *= gain;
    }
    apply_edge_fade(&mut mono, 2);
    let left = mono
        .iter()
        .map(|sample| sample * 0.707_106_781_186_547_6)
        .collect::<Vec<_>>();
    (left.clone(), left)
}

fn add_reviewed_warning_gated_dyad(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    first_hz: f64,
    second_hz: f64,
    amplitude: f64,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let mut first_phase = 0.0;
    let mut second_phase = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length.max(1) as f64;
        first_phase += 2.0 * PI * first_hz / f64::from(SAMPLE_RATE_HZ);
        second_phase += 2.0 * PI * second_hz / f64::from(SAMPLE_RATE_HZ);
        let attack = (position / 0.055).min(1.0);
        let release = ((1.0 - position) / 0.22).clamp(0.0, 1.0);
        let envelope = attack * attack * release;
        samples[start + offset] +=
            amplitude * envelope * (0.68 * first_phase.sin() + 0.32 * second_phase.sin());
    }
}

fn render_notification_crisp_neutral() -> (Vec<f64>, Vec<f64>) {
    let frames = 280 * SAMPLE_RATE_HZ as usize / 1_000;
    let mut left = vec![0.0_f64; frames];
    let mut right = vec![0.0_f64; frames];
    let start = 14 * SAMPLE_RATE_HZ as usize / 1_000;
    let length = 150 * SAMPLE_RATE_HZ as usize / 1_000;
    let mut phase = 0.0_f64;
    for offset in 0..length {
        let position = offset as f64 / length as f64;
        let frequency = 587.33 + (659.25 - 587.33) * position;
        phase += 2.0 * PI * frequency / f64::from(SAMPLE_RATE_HZ);
        let attack = (position / 0.025).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-5.0 * position).exp();
        let tone = envelope * (phase.sin() + 0.055 * (2.0 * phase + 0.19).sin());
        left[start + offset] = tone;
        right[start + offset] = tone * 0.985;
    }
    remove_mean(&mut left);
    remove_mean(&mut right);
    let peak = left
        .iter()
        .chain(&right)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(-8.0 / 20.0) / peak;
    for sample in left.iter_mut().chain(&mut right) {
        *sample *= gain;
    }
    apply_edge_fade(&mut left, 2);
    apply_edge_fade(&mut right, 2);
    (left, right)
}

fn render_material_neutral(event_id: SystemInteractionEventId) -> (Vec<f64>, Vec<f64>) {
    let duration_ms = match event_id {
        SystemInteractionEventId::ToggleOn | SystemInteractionEventId::ToggleOff => 420,
        SystemInteractionEventId::PanelOpen => 620,
        _ => unreachable!("material renderer is restricted to three reviewed events"),
    };
    let frames = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let mut mono = vec![0.0_f64; frames];
    match event_id {
        SystemInteractionEventId::ToggleOn => {
            add_material_contact(&mut mono, 22, 205.0, 0.58, 11);
            add_material_state_motion(&mut mono, 118, 82, 245.0, 345.0, 0.24, 23);
            add_material_contact(&mut mono, 128, 330.0, 0.76, 37);
        }
        SystemInteractionEventId::ToggleOff => {
            add_material_contact(&mut mono, 22, 325.0, 0.62, 43);
            add_material_state_motion(&mut mono, 118, 82, 340.0, 235.0, 0.22, 59);
            add_material_contact(&mut mono, 128, 190.0, 0.74, 71);
        }
        SystemInteractionEventId::PanelOpen => {
            add_material_contact(&mut mono, 24, 185.0, 0.28, 83);
            add_material_panel_motion(&mut mono, 112, 230, 97);
            add_material_contact(&mut mono, 354, 285.0, 0.42, 109);
        }
        _ => unreachable!("material renderer is restricted to three reviewed events"),
    }
    remove_mean(&mut mono);
    normalize_material_peak(&mut mono, -9.5);
    apply_edge_fade(&mut mono, 3);
    let mut left = mono.clone();
    let mut right = vec![0.0; frames];
    let delay = 7_usize;
    for index in 0..frames {
        let delayed = if index >= delay {
            mono[index - delay]
        } else {
            0.0
        };
        left[index] = 0.96 * mono[index] + 0.04 * delayed;
        right[index] = 0.94 * mono[index] + 0.06 * delayed;
    }
    let stereo_peak = left
        .iter()
        .chain(&right)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let target = 10.0_f64.powf(-9.5 / 20.0);
    let correction = target / stereo_peak;
    for value in left.iter_mut().chain(&mut right) {
        *value *= correction;
    }
    (left, right)
}

fn add_material_contact(
    samples: &mut [f64],
    start_ms: usize,
    body_hz: f64,
    amount: f64,
    salt: usize,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = 58 * SAMPLE_RATE_HZ as usize / 1_000;
    let mut smooth_noise = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let time = offset as f64 / f64::from(SAMPLE_RATE_HZ);
        let raw = deterministic_noise(start + offset, salt);
        smooth_noise += 0.07 * (raw - smooth_noise);
        let click = smooth_noise * (-time / 0.0085).exp();
        let body = (2.0 * PI * body_hz * time).sin() * (-time / 0.032).exp();
        let soft_edge = (time / 0.0018).min(1.0);
        samples[start + offset] += amount * soft_edge * (0.46 * click + 0.54 * body);
    }
}

#[allow(clippy::too_many_arguments)]
fn add_material_state_motion(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    end_hz: f64,
    amount: f64,
    salt: usize,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let mut phase = 0.0;
    let mut smooth_noise = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length as f64;
        let frequency = start_hz + (end_hz - start_hz) * position;
        phase += 2.0 * PI * frequency / f64::from(SAMPLE_RATE_HZ);
        let window = (PI * position).sin().powi(2);
        let raw = deterministic_noise(start + offset, salt);
        smooth_noise += 0.10 * (raw - smooth_noise);
        samples[start + offset] += amount * window * (0.58 * phase.sin() + 0.18 * smooth_noise);
    }
}

fn add_material_panel_motion(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    salt: usize,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let mut low_noise = 0.0;
    let mut phase = 0.0;
    for offset in 0..length.min(samples.len().saturating_sub(start)) {
        let position = offset as f64 / length as f64;
        let raw = deterministic_noise(start + offset, salt);
        low_noise += (0.012 + 0.018 * position) * (raw - low_noise);
        phase += 2.0 * PI * (150.0 + 145.0 * position) / f64::from(SAMPLE_RATE_HZ);
        let window = (PI * position).sin().powf(0.75);
        let texture = low_noise * (0.74 - 0.28 * position);
        let direction = phase.sin() * 0.13;
        samples[start + offset] += 0.48 * window * (texture + direction);
    }
}

fn normalize_material_peak(samples: &mut [f64], target_dbfs: f64) {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    let gain = 10.0_f64.powf(target_dbfs / 20.0) / peak;
    for sample in samples {
        *sample *= gain;
    }
}

fn render_non_regression_neutral(
    event_id: SystemInteractionEventId,
) -> Result<Vec<u8>, SystemInteractionTemplateError> {
    let (target_ms, target_peak_dbfs, target_active_rms_dbfs) = match event_id {
        SystemInteractionEventId::Hover => (180, -15.0, -23.5),
        SystemInteractionEventId::ProgressIncrement => (360, -12.0, -21.0),
        SystemInteractionEventId::WorkflowStepAdvanced => (720, -11.0, -21.0),
        _ => unreachable!("non-regression renderer is restricted to three reviewed events"),
    };
    let frames = target_ms as usize * SAMPLE_RATE_HZ as usize / 1_000;
    let mut samples = vec![0.0; frames];
    match event_id {
        SystemInteractionEventId::Hover => {
            add_non_regression_colored_contact(
                &mut samples,
                22,
                46,
                900.0,
                3_200.0,
                0.56,
                0xA17E_0201,
            );
            add_non_regression_sine_pulse(&mut samples, 28, 42, 285.0, 285.0, 0.045, 0.0);
            compress_non_regression_crest(&mut samples, 2.4);
        }
        SystemInteractionEventId::ProgressIncrement => {
            add_non_regression_sine_pulse(&mut samples, 45, 95, 300.0, 385.0, 0.30, 0.04);
            add_non_regression_colored_contact(
                &mut samples,
                48,
                32,
                850.0,
                2_800.0,
                0.20,
                0xB009_0101,
            );
            add_non_regression_sine_pulse(&mut samples, 168, 82, 455.0, 455.0, 0.24, 0.03);
        }
        SystemInteractionEventId::WorkflowStepAdvanced => {
            add_non_regression_motion_texture(
                &mut samples,
                82,
                210,
                280.0,
                1_600.0,
                0.38,
                0xF10A_0301,
            );
            add_non_regression_colored_contact(
                &mut samples,
                362,
                42,
                480.0,
                1_800.0,
                0.31,
                0xF10A_0201,
            );
            add_non_regression_sine_pulse(&mut samples, 368, 128, 220.0, 185.0, 0.40, 0.035);
        }
        _ => unreachable!("non-regression renderer is restricted to three reviewed events"),
    }
    remove_mean(&mut samples);
    normalize_non_regression_active(&mut samples, target_active_rms_dbfs, target_peak_dbfs)?;
    apply_non_regression_edge_fade(&mut samples, 2);
    Ok(encode_pcm24_stereo_wav(&samples, &samples))
}

#[allow(clippy::too_many_arguments)]
fn add_non_regression_sine_pulse(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    start_hz: f64,
    end_hz: f64,
    amplitude: f64,
    harmonic: f64,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let mut phase = 0.0;
    for offset in 0..length {
        let position = offset as f64 / length.max(1) as f64;
        let frequency = start_hz + (end_hz - start_hz) * position;
        phase += 2.0 * PI * frequency / f64::from(SAMPLE_RATE_HZ);
        let attack = (position / 0.075).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-5.2 * position).exp();
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * (phase.sin() + harmonic * (2.0 * phase + 0.17).sin());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn add_non_regression_colored_contact(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    low_hz: f64,
    high_hz: f64,
    amplitude: f64,
    mut state: u32,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let low_alpha = 1.0 - (-2.0 * PI * high_hz / f64::from(SAMPLE_RATE_HZ)).exp();
    let high_alpha = 1.0 - (-2.0 * PI * low_hz / f64::from(SAMPLE_RATE_HZ)).exp();
    let mut low_state = 0.0;
    let mut high_state = 0.0;
    for offset in 0..length {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let white = (f64::from(state) / f64::from(u32::MAX)) * 2.0 - 1.0;
        low_state += low_alpha * (white - low_state);
        high_state += high_alpha * (low_state - high_state);
        let band = low_state - high_state;
        let position = offset as f64 / length.max(1) as f64;
        let attack = (position / 0.06).min(1.0);
        let envelope = (0.5 - 0.5 * (PI * attack).cos()) * (-6.8 * position).exp();
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * band;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn add_non_regression_motion_texture(
    samples: &mut [f64],
    start_ms: usize,
    duration_ms: usize,
    low_hz: f64,
    high_hz: f64,
    amplitude: f64,
    mut state: u32,
) {
    let start = start_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let length = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    let low_alpha = 1.0 - (-2.0 * PI * high_hz / f64::from(SAMPLE_RATE_HZ)).exp();
    let high_alpha = 1.0 - (-2.0 * PI * low_hz / f64::from(SAMPLE_RATE_HZ)).exp();
    let mut low_state = 0.0;
    let mut high_state = 0.0;
    for offset in 0..length {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let white = (f64::from(state) / f64::from(u32::MAX)) * 2.0 - 1.0;
        low_state += low_alpha * (white - low_state);
        high_state += high_alpha * (low_state - high_state);
        let position = offset as f64 / length.max(1) as f64;
        let envelope = (PI * position).sin().powi(2);
        if let Some(value) = samples.get_mut(start + offset) {
            *value += amplitude * envelope * (low_state - high_state);
        }
    }
}

fn compress_non_regression_crest(samples: &mut [f64], drive: f64) {
    let peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if peak <= 0.0 {
        return;
    }
    let normalizer = drive.tanh();
    for value in samples {
        *value = (drive * (*value / peak)).tanh() / normalizer;
    }
}

fn normalize_non_regression_active(
    samples: &mut [f64],
    target_rms_dbfs: f64,
    target_peak_dbfs: f64,
) -> Result<(), SystemInteractionTemplateError> {
    let initial_peak = samples
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !initial_peak.is_finite() || initial_peak <= 0.001 {
        return Err(SystemInteractionTemplateError::new(
            SystemInteractionTemplateErrorCode::RenderFailed,
            "reviewed non-regression candidate is silent or non-finite",
        ));
    }
    let threshold = initial_peak * 0.01;
    let active = samples
        .iter()
        .copied()
        .filter(|value| value.abs() >= threshold)
        .collect::<Vec<_>>();
    if active.len() < SAMPLE_RATE_HZ as usize / 200 {
        return Err(SystemInteractionTemplateError::new(
            SystemInteractionTemplateErrorCode::RenderFailed,
            "reviewed non-regression candidate active window is too short",
        ));
    }
    let rms = (active.iter().map(|value| value * value).sum::<f64>() / active.len() as f64).sqrt();
    let rms_gain = 10.0_f64.powf(target_rms_dbfs / 20.0) / rms;
    let peak_gain = 10.0_f64.powf(target_peak_dbfs / 20.0) / initial_peak;
    let gain = rms_gain.min(peak_gain);
    for value in samples {
        *value *= gain;
    }
    Ok(())
}

fn apply_non_regression_edge_fade(samples: &mut [f64], duration_ms: usize) {
    let frames = duration_ms * SAMPLE_RATE_HZ as usize / 1_000;
    for index in 0..frames.min(samples.len() / 2) {
        let gain = (0.5 * PI * index as f64 / frames.max(1) as f64)
            .sin()
            .powi(2);
        samples[index] *= gain;
        let tail = samples.len() - 1 - index;
        samples[tail] *= gain;
    }
}

fn render_samples(
    event: EventSpec,
    archetype: Archetype,
) -> Result<(Vec<f64>, Vec<f64>), SystemInteractionTemplateError> {
    let controls = archetype.controls();
    let length = (u64::from(event.target_ms) * u64::from(SAMPLE_RATE_HZ) / 1_000) as usize;
    let mut left = vec![0.0; length];
    let mut right = vec![0.0; length];
    let attack_s = f64::from(controls.attack_ms) / 1_000.0;
    let decay_s = (f64::from(controls.decay_ms) / 1_000.0 * 0.58).max(0.040);
    let width = f64::from(controls.width_milli) / 1_000.0;
    let modulation = f64::from(controls.modulation_milli) / 1_000.0;
    let saturation = f64::from(controls.saturation_milli) / 1_000.0;
    for (pulse_index, pulse) in event.pulses.iter().enumerate() {
        let start = (u64::from(pulse.start_ms) * u64::from(SAMPLE_RATE_HZ) / 1_000) as usize;
        let duration_s = f64::from(pulse.duration_ms) / 1_000.0;
        let render_s = ((length - start) as f64 / f64::from(SAMPLE_RATE_HZ))
            .min(duration_s + f64::from(controls.tail_ms) / 1_000.0 + 0.08);
        let render_samples = (render_s * f64::from(SAMPLE_RATE_HZ)).round() as usize;
        let mut phase = 0.0;
        for offset in 0..render_samples {
            let time_s = offset as f64 / f64::from(SAMPLE_RATE_HZ);
            let position = (time_s / duration_s).min(1.0);
            let frequency = pulse.start_hz + (pulse.end_hz - pulse.start_hz) * position;
            let motion = style_motion(archetype, time_s, modulation);
            phase += 2.0 * PI * frequency * motion / f64::from(SAMPLE_RATE_HZ);
            let attack =
                (0.5 * PI * (time_s / attack_s.max(1.0 / f64::from(SAMPLE_RATE_HZ))).min(1.0))
                    .sin()
                    .powi(2);
            let mut envelope = attack * (-time_s / decay_s).exp();
            if time_s > duration_s {
                envelope *= (-(time_s - duration_s)
                    / (f64::from(controls.tail_ms) / 2_600.0).max(0.025))
                .exp();
            }
            let noise = deterministic_noise(offset, archetype as usize * 19 + pulse_index * 37);
            let mut value = envelope * source_sample(archetype, phase, time_s, noise, pulse_index);
            if archetype == Archetype::MinimalZen {
                value *= (-time_s / 0.065).exp();
            }
            value += transient_sample(archetype, time_s, noise, phase);
            value *= pulse.amplitude;
            if saturation > 0.0 {
                let drive = 1.0 + 2.2 * saturation;
                value = (value * drive).tanh() / drive.tanh();
            }
            let pan_motion = match archetype {
                Archetype::HolographicAir | Archetype::FantasyRune => {
                    0.32 * (2.0 * PI * (1.8 + pulse_index as f64) * time_s).sin()
                }
                Archetype::CyberGlitch => {
                    0.48 * if (time_s * 24.0) as usize % 2 == 0 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                _ => 0.0,
            };
            let base_pan =
                (if pulse_index % 2 == 0 { -0.24 } else { 0.24 }) * width + pan_motion * width;
            let pan = base_pan.clamp(-0.82, 0.82);
            let index = start + offset;
            left[index] += value * ((1.0 - pan) * 0.5).sqrt();
            right[index] += value * ((1.0 + pan) * 0.5).sqrt();
        }
    }
    let delay_samples =
        (((17.0 + (36.0 * width).round()) / 1_000.0) * f64::from(SAMPLE_RATE_HZ)).round() as usize;
    let tail_gain = (f64::from(controls.tail_ms) / 1_800.0).min(0.28);
    if tail_gain > 0.015 {
        let dry_left = left.clone();
        let dry_right = right.clone();
        for index in delay_samples..length {
            left[index] += dry_right[index - delay_samples] * tail_gain;
            right[index] += dry_left[index - delay_samples] * tail_gain * 0.91;
        }
    }
    remove_mean(&mut left);
    remove_mean(&mut right);
    let peak = left
        .iter()
        .chain(&right)
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max);
    if !peak.is_finite() || peak <= 0.05 {
        return Err(SystemInteractionTemplateError::new(
            SystemInteractionTemplateErrorCode::RenderFailed,
            "renderer produced silence or non-finite audio",
        ));
    }
    let gain = event.target_peak / peak;
    for value in left.iter_mut().chain(&mut right) {
        *value *= gain;
    }
    Ok((left, right))
}

fn style_motion(archetype: Archetype, time_s: f64, modulation: f64) -> f64 {
    match archetype {
        Archetype::PlayfulBubble => 1.0 + 0.085 * (-time_s / 0.055).exp(),
        Archetype::BioOrganic => 1.0 + 0.018 * (2.0 * PI * 7.0 * time_s).sin(),
        Archetype::CyberGlitch => {
            1.0 + 0.012
                * if (time_s * 35.0) as usize % 2 == 0 {
                    1.0
                } else {
                    -1.0
                }
        }
        Archetype::HolographicAir => 1.0 + 0.008 * modulation * (2.0 * PI * 11.0 * time_s).sin(),
        _ => 1.0,
    }
}

fn deterministic_noise(index: usize, salt: usize) -> f64 {
    let mut value = (index as u32 + 1)
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add((salt as u32).wrapping_mul(0x85EB_CA77));
    value ^= value >> 16;
    value = value.wrapping_mul(0x7FEB_352D);
    value ^= value >> 15;
    f64::from(value & 0xFFFF) / 32_767.5 - 1.0
}

fn triangle(phase: f64) -> f64 {
    2.0 / PI * phase.sin().asin()
}

fn source_sample(style: Archetype, phase: f64, time_s: f64, noise: f64, pulse_index: usize) -> f64 {
    match style {
        Archetype::NeutralClear => phase.sin() + 0.14 * (2.0 * phase + 0.17).sin(),
        Archetype::SoftRound => {
            0.82 * phase.sin() + 0.13 * (0.5 * phase).sin() + 0.035 * (2.0 * phase + 0.2).sin()
        }
        Archetype::CrystalTech => {
            let fm = (phase
                + 1.25
                    * (-time_s / 0.11).exp()
                    * (2.0 * PI * (83.0 + 17.0 * pulse_index as f64) * time_s).sin())
            .sin();
            fm + 0.18 * (2.0 * phase + 0.4).sin() + 0.07 * (3.0 * phase + 0.8).sin()
        }
        Archetype::MechanicalTactile => {
            0.56 * phase.sin() + 0.27 * (1.414 * phase + 0.4).sin() + 0.10 * noise
        }
        Archetype::RetroPixel => {
            let raw = 0.76 * phase.sin().signum() + 0.18 * triangle(2.0 * phase);
            (raw * 7.0).round() / 7.0
        }
        Archetype::PlayfulBubble => {
            0.80 * (phase + 0.42 * (2.0 * PI * 13.0 * time_s).sin()).sin()
                + 0.15 * (2.0 * phase).sin()
        }
        Archetype::DarkCinematic => 0.54 * phase.sin() + 0.33 * (0.5 * phase).sin() + 0.08 * noise,
        Archetype::LuxuryGlass => {
            0.58 * phase.sin() + 0.27 * (2.71 * phase + 0.2).sin() + 0.13 * (4.07 * phase).sin()
        }
        Archetype::WarmAnalog => {
            let drift = 0.018 * (2.0 * PI * 4.2 * time_s + pulse_index as f64).sin();
            let chorus = 0.12 * (2.0 * PI * 3.1 * time_s + 0.7 * pulse_index as f64).sin();
            0.48 * triangle(phase + drift)
                + 0.25 * triangle(0.995 * phase + 0.8 + chorus)
                + 0.16 * (2.0 * phase).sin()
        }
        Archetype::MinimalZen => 0.94 * phase.sin(),
        Archetype::ArcadePunch => {
            0.43 * phase.sin().signum()
                + 0.29 * triangle(1.5 * phase + 0.2)
                + 0.18 * (3.93 * phase + 0.4).sin()
        }
        Archetype::HolographicAir => {
            let shimmer = (phase + 1.8 * (2.0 * PI * 31.0 * time_s).sin()).sin();
            0.54 * shimmer + 0.19 * (2.0 * phase).sin() + 0.16 * noise
        }
        Archetype::IndustrialRugged => {
            0.40 * phase.sin()
                + 0.30 * (1.73 * phase).sin()
                + 0.20 * (2.37 * phase + 0.6).sin()
                + 0.22 * noise
        }
        Archetype::FantasyRune => {
            let tremolo = 0.78 + 0.22 * (2.0 * PI * 6.5 * time_s).sin();
            tremolo
                * (0.55 * phase.sin()
                    + 0.24 * (2.0 * phase).sin()
                    + 0.15 * (3.01 * phase + 0.5).sin())
        }
        Archetype::BioOrganic => {
            let wobble = 1.0 + 0.22 * (2.0 * PI * 9.0 * time_s + 0.7 * pulse_index as f64).sin();
            0.64 * phase.sin() * wobble + 0.18 * (2.43 * phase).sin() + 0.12 * noise
        }
        Archetype::CyberGlitch => {
            let gate = if ((time_s * 92.0) as usize + pulse_index) % 5 == 1
                || ((time_s * 92.0) as usize + pulse_index) % 5 == 4
            {
                0.12
            } else {
                1.0
            };
            let crushed =
                ((phase + 0.8 * (2.0 * PI * 47.0 * time_s).sin()).sin() * 6.0).round() / 6.0;
            gate * (0.72 * crushed + 0.20 * noise)
        }
    }
}

fn transient_sample(style: Archetype, time_s: f64, noise: f64, phase: f64) -> f64 {
    match style {
        Archetype::NeutralClear => 0.065 * (3.6 * phase).sin() * (-time_s / 0.0035).exp(),
        Archetype::SoftRound => 0.055 * noise * (-time_s / 0.018).exp(),
        Archetype::CrystalTech => 0.10 * (5.2 * phase).sin() * (-time_s / 0.008).exp(),
        Archetype::MechanicalTactile | Archetype::IndustrialRugged => {
            (0.34 * noise + 0.16 * (5.3 * phase).sin()) * (-time_s / 0.009).exp()
        }
        Archetype::RetroPixel | Archetype::ArcadePunch | Archetype::CyberGlitch => {
            0.24 * (7.0 * phase).sin() * (-time_s / 0.004).exp()
        }
        Archetype::LuxuryGlass | Archetype::FantasyRune => {
            0.13 * (4.8 * phase).sin() * (-time_s / 0.014).exp()
        }
        Archetype::PlayfulBubble | Archetype::BioOrganic => 0.16 * noise * (-time_s / 0.018).exp(),
        Archetype::MinimalZen => 0.10 * noise * (-time_s / 0.006).exp(),
        Archetype::DarkCinematic | Archetype::WarmAnalog | Archetype::HolographicAir => {
            0.07 * noise * (-time_s / 0.024).exp()
        }
    }
}

fn remove_mean(values: &mut [f64]) {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    for value in values {
        *value -= mean;
    }
}

fn apply_edge_fade(values: &mut [f64], duration_ms: usize) {
    let length = (duration_ms * SAMPLE_RATE_HZ as usize / 1_000).min(values.len() / 2);
    for index in 0..length {
        let gain = 0.5 - 0.5 * (PI * index as f64 / length.max(1) as f64).cos();
        values[index] *= gain;
        let tail = values.len() - 1 - index;
        values[tail] *= gain;
    }
}

fn encode_pcm24_stereo_wav(left: &[f64], right: &[f64]) -> Vec<u8> {
    debug_assert_eq!(left.len(), right.len());
    let data_size = (left.len() * 6) as u32;
    let mut output = Vec::with_capacity(44 + data_size as usize);
    output.extend_from_slice(b"RIFF");
    output.extend_from_slice(&(36 + data_size).to_le_bytes());
    output.extend_from_slice(b"WAVEfmt ");
    output.extend_from_slice(&16_u32.to_le_bytes());
    output.extend_from_slice(&1_u16.to_le_bytes());
    output.extend_from_slice(&2_u16.to_le_bytes());
    output.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    output.extend_from_slice(&(SAMPLE_RATE_HZ * 6).to_le_bytes());
    output.extend_from_slice(&6_u16.to_le_bytes());
    output.extend_from_slice(&24_u16.to_le_bytes());
    output.extend_from_slice(b"data");
    output.extend_from_slice(&data_size.to_le_bytes());
    for (&left_value, &right_value) in left.iter().zip(right) {
        for value in [left_value, right_value] {
            let integer = (value * 8_388_607.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            output.extend_from_slice(&integer.to_le_bytes()[..3]);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, Default)]
    struct MemoryManagedWriter {
        write: Mutex<Option<(String, Vec<u8>, String)>>,
    }

    impl SystemInteractionManagedAssetWriterPort for MemoryManagedWriter {
        fn write_verified(
            &self,
            relative_path: &str,
            bytes: &[u8],
            expected_sha256: &str,
        ) -> Result<(), SystemInteractionAssetPersistenceError> {
            let mut write = self
                .write
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((existing_path, existing_bytes, existing_sha256)) = write.as_ref() {
                if existing_path != relative_path
                    || existing_bytes != bytes
                    || existing_sha256 != expected_sha256
                {
                    return Err(SystemInteractionAssetPersistenceError::new(
                        "managed writer identity conflict",
                    ));
                }
                return Ok(());
            }
            *write = Some((
                relative_path.to_owned(),
                bytes.to_vec(),
                expected_sha256.to_owned(),
            ));
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct MemoryAssetRegistrar {
        asset: Mutex<Option<ProjectAsset>>,
    }

    impl SystemInteractionProjectAssetRegistrarPort for MemoryAssetRegistrar {
        fn register_generated_asset(
            &self,
            asset: ProjectAsset,
            _saved_at: &str,
        ) -> Result<SystemInteractionProjectAssetRegistration, SystemInteractionAssetPersistenceError>
        {
            let mut stored = self
                .asset
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(existing) = stored.as_ref() {
                if existing != &asset {
                    return Err(SystemInteractionAssetPersistenceError::new(
                        "project asset identity conflict",
                    ));
                }
                return Ok(SystemInteractionProjectAssetRegistration {
                    created: false,
                    project_revision: 1,
                });
            }
            *stored = Some(asset);
            Ok(SystemInteractionProjectAssetRegistration {
                created: true,
                project_revision: 1,
            })
        }
    }

    #[derive(Debug)]
    struct FixedAssetClock;

    impl SystemInteractionAssetClockPort for FixedAssetClock {
        fn now_rfc3339(&self) -> String {
            "2026-08-22T00:00:00.000Z".to_owned()
        }
    }

    fn standard(
        event_id: SystemInteractionEventId,
        archetype: Archetype,
    ) -> SystemInteractionTemplateRequestV1 {
        SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: format!(
                "system-{}-{}",
                event_id.as_str(),
                archetype.style_id().replace('_', "-")
            ),
            mode: SystemInteractionTemplateMode::Standard,
            standard: Some(SystemInteractionStandardTemplateV1 {
                event_id,
                style_id: archetype.style_id().to_owned(),
            }),
            custom: None,
        }
    }

    #[test]
    fn standard_matrix_renders_30_human_scoped_cells_and_blocks_cross_style_semantic_gaps() {
        let service = SystemInteractionTemplateService::new();
        let mut outputs = HashSet::new();
        for archetype in Archetype::ALL {
            let request = standard(SystemInteractionEventId::Confirm, archetype);
            let first = service
                .render(&request)
                .expect("render reviewed confirm style");
            let second = service.render(&request).expect("render deterministically");
            assert_eq!(first.wav_bytes, second.wav_bytes);
            assert_eq!(&first.wav_bytes[..4], b"RIFF");
            assert_eq!(&first.wav_bytes[8..12], b"WAVE");
            assert_eq!(first.sample_rate_hz, 48_000);
            assert_eq!(first.channels, 2);
            assert_eq!(first.sample_width_bits, 24);
            assert!(outputs.insert(first.wav_bytes));
        }
        let error = service
            .render(&standard(
                SystemInteractionEventId::Error,
                Archetype::NeutralClear,
            ))
            .expect("reviewed neutral error cell");
        assert!(outputs.insert(error.wav_bytes));
        let notification = standard(
            SystemInteractionEventId::Notification,
            Archetype::NeutralClear,
        );
        let first = service
            .render(&notification)
            .expect("reviewed notification neutral cell");
        let second = service
            .render(&notification)
            .expect("deterministic reviewed notification neutral cell");
        assert_eq!(first.wav_bytes, second.wav_bytes);
        assert!(outputs.insert(first.wav_bytes));
        assert_eq!(outputs.len(), 18);

        let expansions = [
            (
                SystemInteractionEventId::ToggleOn,
                include_bytes!(
                    "../../../outputs/sfx-batch31/toggle-panel-run-a/02-toggle_on-B.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::ToggleOff,
                include_bytes!(
                    "../../../outputs/sfx-batch31/toggle-panel-run-a/04-toggle_off-B.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::PanelOpen,
                include_bytes!(
                    "../../../outputs/sfx-batch31/toggle-panel-run-a/06-panel_open-B.wav"
                )
                .as_slice(),
            ),
        ];
        for (event_id, reviewed_bytes) in expansions {
            let rendered = service
                .render(&standard(event_id, Archetype::NeutralClear))
                .expect("reviewed expansion cell");
            assert_eq!(rendered.wav_bytes, reviewed_bytes);
            assert!(outputs.insert(rendered.wav_bytes));
        }
        assert_eq!(outputs.len(), 21);

        let reviewed_anchors = [
            (
                SystemInteractionEventId::Hover,
                include_bytes!(
                    "../../../outputs/sfx-batch25/non-regression-run-e/02-hover-B.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::ProgressIncrement,
                include_bytes!(
                    "../../../outputs/sfx-batch25/non-regression-run-e/06-progress_increment-B.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::WorkflowStepAdvanced,
                include_bytes!(
                    "../../../outputs/sfx-batch25/non-regression-run-e/08-workflow_step_advanced-B.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::DeleteCommit,
                include_bytes!(
                    "../../../outputs/sfx-batch22/system-interaction-v2-final-review-v1/04-delete_commit.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::PanelClose,
                include_bytes!(
                    "../../../outputs/sfx-batch22/system-interaction-v2-final-review-v1/06-panel_close.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::Denied,
                include_bytes!(
                    "../../../outputs/sfx-batch21/system-interaction-event-grammar-v1/review/10-denied.wav"
                )
                .as_slice(),
            ),
            (
                SystemInteractionEventId::Achievement,
                include_bytes!(
                    "../../../outputs/sfx-batch21/system-interaction-event-grammar-v1/review/11-achievement.wav"
                )
                .as_slice(),
            ),
        ];
        for (event_id, reviewed_bytes) in reviewed_anchors {
            let first = service
                .render(&standard(event_id, Archetype::NeutralClear))
                .expect("reviewed anchor cell");
            let second = service
                .render(&standard(event_id, Archetype::NeutralClear))
                .expect("reviewed anchor deterministic rerender");
            assert_eq!(first.wav_bytes, second.wav_bytes);
            assert_eq!(first.wav_bytes, reviewed_bytes);
            assert!(outputs.insert(first.wav_bytes));
        }
        assert_eq!(outputs.len(), 28);

        let warning = service
            .render(&standard(
                SystemInteractionEventId::Warning,
                Archetype::NeutralClear,
            ))
            .expect("Batch 37 reviewed neutral warning cell");
        assert_eq!(
            warning.wav_bytes,
            include_bytes!(
                "../../../outputs/sfx-batch37/warning-redesign-run-a/01-warning-redesign-a.wav"
            )
            .as_slice()
        );
        assert!(outputs.insert(warning.wav_bytes));
        assert_eq!(outputs.len(), 29);

        let select = service
            .render(&standard(
                SystemInteractionEventId::Select,
                Archetype::NeutralClear,
            ))
            .expect("Batch 39 reviewed neutral select cell");
        assert_eq!(
            select.wav_bytes,
            include_bytes!(
                "../../../outputs/sfx-batch39/select-designed-run-a/01-select-candidate-a.wav"
            )
            .as_slice()
        );
        assert!(outputs.insert(select.wav_bytes));
        assert_eq!(outputs.len(), 30);

        for event_id in [
            SystemInteractionEventId::Error,
            SystemInteractionEventId::Warning,
            SystemInteractionEventId::Notification,
            SystemInteractionEventId::ToggleOn,
            SystemInteractionEventId::ToggleOff,
            SystemInteractionEventId::PanelOpen,
            SystemInteractionEventId::Hover,
            SystemInteractionEventId::Select,
            SystemInteractionEventId::ProgressIncrement,
            SystemInteractionEventId::WorkflowStepAdvanced,
            SystemInteractionEventId::DeleteCommit,
            SystemInteractionEventId::PanelClose,
            SystemInteractionEventId::Denied,
            SystemInteractionEventId::Achievement,
        ] {
            for archetype in Archetype::ALL {
                if archetype == Archetype::NeutralClear {
                    continue;
                }
                assert_eq!(
                    service
                        .render(&standard(event_id, archetype))
                        .expect_err("unreviewed event-style cell must remain blocked")
                        .code(),
                    SystemInteractionTemplateErrorCode::DescriptionUnsupported
                );
            }
        }
    }

    #[test]
    fn custom_description_resolves_content_and_style_before_rendering() {
        let service = SystemInteractionTemplateService::new();
        let request = SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: "custom-confirm-001".to_owned(),
            mode: SystemInteractionTemplateMode::Custom,
            standard: None,
            custom: Some(SystemInteractionCustomTemplateV1 {
                description: "生成一个克制的机械触感确认成功音".to_owned(),
                locale: SystemInteractionLocale::ZhCn,
            }),
        };
        let rendered = service
            .render(&request)
            .expect("resolve and render custom template");
        assert_eq!(
            rendered.resolution.event_id,
            SystemInteractionEventId::Confirm
        );
        assert_eq!(rendered.resolution.style_id, "mechanical_tactile--balanced");
        assert_eq!(
            rendered.resolution.resolution_engine,
            SystemInteractionResolutionEngine::DeterministicTextV1
        );
        assert!(rendered.resolution.production_ready);
        assert!(!rendered.resolution.suite_style_standard_granted);
        assert_eq!(
            rendered.resolution.sonic_family_authority_payload_sha256,
            SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_SHA256
        );
        assert!(!rendered.resolution.raw_dsp_controls_exposed);
    }

    #[test]
    fn strict_mode_style_and_description_boundaries_fail_closed() {
        let service = SystemInteractionTemplateService::new();
        let mut request = standard(SystemInteractionEventId::Confirm, Archetype::NeutralClear);
        request.standard.as_mut().expect("standard").style_id = "crystal_tech--spacious".to_owned();
        assert_eq!(
            service
                .resolve(&request)
                .expect_err("unqualified palette")
                .code(),
            SystemInteractionTemplateErrorCode::UnsupportedStyle
        );
        let ambiguous = SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: "custom-ambiguous-001".to_owned(),
            mode: SystemInteractionTemplateMode::Custom,
            standard: None,
            custom: Some(SystemInteractionCustomTemplateV1 {
                description: "机械触感和复古像素的确认错误音".to_owned(),
                locale: SystemInteractionLocale::ZhCn,
            }),
        };
        assert_eq!(
            service
                .resolve(&ambiguous)
                .expect_err("ambiguous description")
                .code(),
            SystemInteractionTemplateErrorCode::AmbiguousDescription
        );
    }

    #[test]
    fn event_qualification_registry_is_exact_and_machine_scores_cannot_promote() {
        let registry =
            decode_event_qualification_registry(SYSTEM_INTERACTION_EVENT_QUALIFICATION_JSON)
                .expect("canonical event qualification registry");
        assert_eq!(registry.events.len(), 14);
        let select = registry
            .events
            .iter()
            .find(|record| record.event_id == "select")
            .expect("select disposition");
        assert_eq!(
            select.status,
            SystemInteractionEventQualificationStatus::ExperimentalUnqualified
        );
        assert_eq!(
            select.reason,
            SystemInteractionEventQualificationReason::HumanSemanticUnstable
        );

        let mut score_promotion: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_QUALIFICATION_JSON)
                .expect("registry value");
        score_promotion["machine_scores_can_promote"] = serde_json::Value::Bool(true);
        assert!(decode_event_qualification_registry(&score_promotion.to_string()).is_err());

        let mut forged_select: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_QUALIFICATION_JSON)
                .expect("registry value");
        forged_select["events"][5]["status"] =
            serde_json::Value::String("production_ready".to_owned());
        forged_select["events"][5]["reason"] =
            serde_json::Value::String("batch16_human_approved".to_owned());
        assert!(decode_event_qualification_registry(&forged_select.to_string()).is_err());

        let mut future_field: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_QUALIFICATION_JSON)
                .expect("registry value");
        future_field["future"] = serde_json::Value::Bool(true);
        assert!(decode_event_qualification_registry(&future_field.to_string()).is_err());

        let override_registry =
            decode_event_style_override_registry(SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_JSON)
                .expect("canonical event-style override registry");
        assert_eq!(override_registry.overrides.len(), 1);

        let mut wrong_gain: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_JSON)
                .expect("override value");
        wrong_gain["overrides"][0]["gain_db_milli"] = serde_json::Value::from(1_501);
        assert!(decode_event_style_override_registry(&wrong_gain.to_string()).is_err());

        let mut forged_style: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_JSON)
                .expect("override value");
        forged_style["overrides"][0]["style_id"] =
            serde_json::Value::String("soft_round--balanced".to_owned());
        assert!(decode_event_style_override_registry(&forged_style.to_string()).is_err());

        let mut override_future: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_STYLE_OVERRIDE_JSON)
                .expect("override value");
        override_future["future"] = serde_json::Value::Bool(true);
        assert!(decode_event_style_override_registry(&override_future.to_string()).is_err());

        let expansion =
            decode_event_style_expansion_registry(SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_JSON)
                .expect("canonical event-style expansion registry");
        assert_eq!(expansion.cells.len(), 3);

        let mut expansion_reordered: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_JSON)
                .expect("expansion value");
        expansion_reordered["cells"]
            .as_array_mut()
            .expect("cells")
            .swap(0, 1);
        assert!(decode_event_style_expansion_registry(&expansion_reordered.to_string()).is_err());

        let mut expansion_scored: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_EVENT_STYLE_EXPANSION_JSON)
                .expect("expansion value");
        expansion_scored["machine_scores_can_promote"] = serde_json::Value::Bool(true);
        assert!(decode_event_style_expansion_registry(&expansion_scored.to_string()).is_err());

        let reviewed = decode_reviewed_anchor_expansion_registry(
            SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_JSON,
        )
        .expect("canonical reviewed-anchor expansion registry");
        assert_eq!(reviewed.cells.len(), 7);

        let mut reviewed_reordered: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_JSON)
                .expect("reviewed anchor value");
        reviewed_reordered["cells"]
            .as_array_mut()
            .expect("cells")
            .swap(0, 1);
        assert!(
            decode_reviewed_anchor_expansion_registry(&reviewed_reordered.to_string()).is_err()
        );

        let mut reviewed_forged: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_REVIEWED_ANCHOR_EXPANSION_JSON)
                .expect("reviewed anchor value");
        reviewed_forged["cells"][6]["reviewed_candidate_sha256"] =
            serde_json::Value::String("0".repeat(64));
        assert!(decode_reviewed_anchor_expansion_registry(&reviewed_forged.to_string()).is_err());

        let scope =
            decode_cross_style_semantic_scope(SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_JSON)
                .expect("canonical cross-style semantic scope");
        assert_eq!(scope.qualified_core_cell_count, 18);
        assert_eq!(scope.qualified_total_cell_count, 30);
        let mut forged_scope: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_JSON)
                .expect("scope value");
        forged_scope["core_events"][2]["allowed_style_ids"] =
            serde_json::json!(["soft_round--balanced"]);
        assert!(decode_cross_style_semantic_scope(&forged_scope.to_string()).is_err());
        let mut scored_scope: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_CROSS_STYLE_SEMANTIC_SCOPE_JSON)
                .expect("scope value");
        scored_scope["machine_scores_can_promote"] = serde_json::Value::Bool(true);
        assert!(decode_cross_style_semantic_scope(&scored_scope.to_string()).is_err());

        let authority =
            decode_sound_expression_authority(SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_JSON)
                .expect("canonical sound expression authority");
        assert_eq!(authority.ai_role, "classification_only");
        assert_eq!(authority.new_mapping_max_candidate_count, 3);
        assert_eq!(authority.anchors.len(), 1);
        assert!(!authority.generalization_from_exact_anchor_allowed);

        let mut generalized: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_JSON)
                .expect("sound expression authority value");
        generalized["generalization_from_exact_anchor_allowed"] = serde_json::Value::Bool(true);
        assert!(decode_sound_expression_authority(&generalized.to_string()).is_err());

        let mut extra_candidate: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_JSON)
                .expect("sound expression authority value");
        extra_candidate["new_mapping_max_candidate_count"] = serde_json::Value::from(4);
        assert!(decode_sound_expression_authority(&extra_candidate.to_string()).is_err());

        let mut forged_anchor: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_JSON)
                .expect("sound expression authority value");
        forged_anchor["anchors"][0]["style_id"] =
            serde_json::Value::String("soft_round--balanced".to_owned());
        assert!(decode_sound_expression_authority(&forged_anchor.to_string()).is_err());
    }

    #[test]
    fn sonic_family_authority_keeps_individual_and_suite_qualification_separate() {
        let authority =
            decode_sonic_family_authority(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)
                .expect("canonical sonic family authority");
        assert!(authority.individual_event_semantics_granted);
        assert!(!authority.suite_style_standard_granted);
        assert_eq!(authority.required_shared_dimensions.len(), 5);
        assert_eq!(authority.current_renderer_families.len(), 15);

        for (field, value) in [
            (
                "suite_style_standard_granted",
                serde_json::Value::Bool(true),
            ),
            (
                "machine_metrics_can_grant_suite_style",
                serde_json::Value::Bool(true),
            ),
            (
                "anchor_selection_status",
                serde_json::Value::String("machine_selected".to_owned()),
            ),
        ] {
            let mut mutation: serde_json::Value =
                serde_json::from_str(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)
                    .expect("sonic family value");
            mutation[field] = value;
            assert!(decode_sonic_family_authority(&mutation.to_string()).is_err());
        }

        let mut pitch_gain_only: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)
                .expect("sonic family value");
        pitch_gain_only["prohibited_shortcuts"][1] =
            serde_json::Value::String("allowed".to_owned());
        assert!(decode_sonic_family_authority(&pitch_gain_only.to_string()).is_err());

        let mut missing_dimension: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)
                .expect("sonic family value");
        missing_dimension["required_shared_dimensions"]
            .as_array_mut()
            .expect("shared dimensions")
            .pop();
        assert!(decode_sonic_family_authority(&missing_dimension.to_string()).is_err());

        let mut forged_family: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)
                .expect("sonic family value");
        forged_family["current_renderer_families"][7]["renderer_family_id"] =
            serde_json::Value::String("material-neutral-v1".to_owned());
        assert!(decode_sonic_family_authority(&forged_family.to_string()).is_err());

        let mut future_field: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_SONIC_FAMILY_AUTHORITY_JSON)
                .expect("sonic family value");
        future_field["future"] = serde_json::Value::Bool(true);
        assert!(decode_sonic_family_authority(&future_field.to_string()).is_err());
    }

    #[derive(Debug)]
    struct FakeAiResolver {
        suggestion: SystemInteractionAiSuggestionV1,
    }

    impl SystemInteractionAiResolverPort for FakeAiResolver {
        fn resolve_description(
            &self,
            _description: &str,
            _locale: SystemInteractionLocale,
        ) -> Result<SystemInteractionAiSuggestionV1, SystemInteractionTemplateError> {
            Ok(self.suggestion.clone())
        }
    }

    #[test]
    fn ai_custom_resolver_can_only_select_a_qualified_structured_event_and_style() {
        let request = SystemInteractionTemplateRequestV1 {
            schema_version: "1.0.0".to_owned(),
            request_id: "custom-ai-001".to_owned(),
            mode: SystemInteractionTemplateMode::Custom,
            standard: None,
            custom: Some(SystemInteractionCustomTemplateV1 {
                description: "请设计一条冷静而昂贵的确认提示".to_owned(),
                locale: SystemInteractionLocale::ZhCn,
            }),
        };
        let service =
            SystemInteractionTemplateService::new().with_ai_resolver(Arc::new(FakeAiResolver {
                suggestion: SystemInteractionAiSuggestionV1 {
                    event_id: SystemInteractionEventId::Confirm,
                    style_id: "luxury_glass--balanced".to_owned(),
                },
            }));
        let resolution = service.resolve(&request).expect("strict AI suggestion");
        assert_eq!(resolution.event_id, SystemInteractionEventId::Confirm);
        assert_eq!(resolution.style_id, "luxury_glass--balanced");
        assert_eq!(
            resolution.resolution_engine,
            SystemInteractionResolutionEngine::AiStructuredV1
        );

        let unqualified =
            SystemInteractionTemplateService::new().with_ai_resolver(Arc::new(FakeAiResolver {
                suggestion: SystemInteractionAiSuggestionV1 {
                    event_id: SystemInteractionEventId::Confirm,
                    style_id: "luxury_glass--spacious".to_owned(),
                },
            }));
        assert_eq!(
            unqualified
                .resolve(&request)
                .expect_err("unqualified AI style")
                .code(),
            SystemInteractionTemplateErrorCode::UnsupportedStyle
        );

        let unreviewed_notification =
            SystemInteractionTemplateService::new().with_ai_resolver(Arc::new(FakeAiResolver {
                suggestion: SystemInteractionAiSuggestionV1 {
                    event_id: SystemInteractionEventId::Notification,
                    style_id: "luxury_glass--balanced".to_owned(),
                },
            }));
        assert_eq!(
            unreviewed_notification
                .resolve(&request)
                .expect_err("AI cannot promote an unreviewed notification cell")
                .code(),
            SystemInteractionTemplateErrorCode::DescriptionUnsupported
        );

        let classified_select =
            SystemInteractionTemplateService::new().with_ai_resolver(Arc::new(FakeAiResolver {
                suggestion: SystemInteractionAiSuggestionV1 {
                    event_id: SystemInteractionEventId::Select,
                    style_id: "neutral_clear--balanced".to_owned(),
                },
            }));
        let select_resolution = classified_select
            .resolve(&request)
            .expect("AI may classify into the exact reviewed select cell");
        assert_eq!(select_resolution.event_id, SystemInteractionEventId::Select);
        assert_eq!(
            select_resolution.sound_expression_authority_payload_sha256,
            SYSTEM_INTERACTION_SOUND_EXPRESSION_AUTHORITY_SHA256
        );

        let generalized_select =
            SystemInteractionTemplateService::new().with_ai_resolver(Arc::new(FakeAiResolver {
                suggestion: SystemInteractionAiSuggestionV1 {
                    event_id: SystemInteractionEventId::Select,
                    style_id: "soft_round--balanced".to_owned(),
                },
            }));
        assert_eq!(
            generalized_select
                .resolve(&request)
                .expect_err("AI cannot generalize the exact select anchor")
                .code(),
            SystemInteractionTemplateErrorCode::DescriptionUnsupported
        );
    }

    #[test]
    fn project_asset_save_is_verified_path_free_and_idempotent() {
        let writer = Arc::new(MemoryManagedWriter::default());
        let registrar = Arc::new(MemoryAssetRegistrar::default());
        let service = SystemInteractionTemplateAssetService::new(
            SystemInteractionTemplateService::new(),
            writer.clone(),
            registrar.clone(),
            Arc::new(FixedAssetClock),
        );
        let request = standard(SystemInteractionEventId::Select, Archetype::NeutralClear);
        let first = service.save(&request).expect("first project asset save");
        let second = service
            .save(&request)
            .expect("idempotent project asset save");
        assert!(!first.idempotent_replay);
        assert!(second.idempotent_replay);
        assert_eq!(first.asset_id, second.asset_id);
        assert_eq!(first.media_sha256, second.media_sha256);
        assert_eq!(first.project_revision, 1);
        assert_eq!(first.sample_rate_hz, 48_000);
        assert_eq!(first.channels, 2);
        assert_eq!(first.sample_width_bits, 24);
        assert!(first.bytes > 44);
        assert!(first.frame_count > 0);

        let write = writer
            .write
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (relative_path, bytes, sha256) = write.as_ref().expect("managed write");
        assert!(relative_path.starts_with("generated/system-interaction/select--"));
        assert!(relative_path.ends_with(".wav"));
        assert_eq!(sha256, &sha256_hex(bytes));
        let asset = registrar
            .asset
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let asset = asset.as_ref().expect("registered asset");
        assert_eq!(asset.asset_id().as_str(), first.asset_id);
        assert_eq!(asset.relative_path(), relative_path);
        assert_eq!(asset.media_sha256(), first.media_sha256);
        assert_eq!(asset.frame_count(), first.frame_count);
    }

    #[test]
    fn production_cell_registry_binds_all_30_exact_outputs_and_fails_closed() {
        let service = SystemInteractionTemplateService::new();
        let registry =
            decode_production_cell_registry(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON)
                .expect("canonical production cell registry");
        assert_eq!(
            sha256_hex(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON.as_bytes()),
            SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_SHA256
        );
        assert_eq!(registry.cells.len(), 30);
        for cell in registry.cells {
            let event_id = SystemInteractionEventId::ALL
                .iter()
                .copied()
                .find(|event_id| event_id.as_str() == cell.event_id)
                .expect("registered event");
            let archetype = Archetype::from_style_id(&cell.style_id).expect("registered style");
            let rendered = service
                .render(&standard(event_id, archetype))
                .expect("exact registered production cell");
            assert_eq!(sha256_hex(&rendered.wav_bytes), cell.production_wav_sha256);
            assert_eq!(
                renderer_family_for(event_id, archetype).as_str(),
                cell.renderer_family_id
            );
        }

        let mut future: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON)
                .expect("production registry JSON");
        future["future"] = serde_json::json!(true);
        assert!(decode_production_cell_registry(&future.to_string()).is_err());

        let mut forged: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON)
                .expect("production registry JSON");
        forged["cells"][0]["production_wav_sha256"] = serde_json::json!("G".repeat(64));
        assert!(decode_production_cell_registry(&forged.to_string()).is_err());

        let mut fake_score: serde_json::Value =
            serde_json::from_str(SYSTEM_INTERACTION_PRODUCTION_CELL_REGISTRY_JSON)
                .expect("production registry JSON");
        fake_score["cells"][0]["binding_kind"] = serde_json::json!("event_score_v1");
        assert!(decode_production_cell_registry(&fake_score.to_string()).is_err());
    }
}
