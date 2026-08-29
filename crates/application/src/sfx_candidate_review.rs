use std::{
    collections::{BTreeMap, HashSet},
    fmt::{Display, Formatter},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use timbre_domain::{ExtensionValue, ProjectDocument};

use crate::{
    GenerationService, JobResult, JobStatus, ProjectDocumentStoreCasOutcome,
    ProjectDocumentStorePort, SfxCategory, SfxMasteringProfile, ValidatedProjectDocument,
    canonical_sha256,
};

pub const SFX_REVIEW_EXTENSION_KEY: &str = "timbre.sfx-review";
pub const SFX_REVIEW_SCHEMA_VERSION: &str = "1.0.0";
const REVIEW_CAS_RETRY_LIMIT: usize = 8;
const MAX_REVIEW_EVENTS: usize = 4_096;
const MAX_REVIEW_BATCHES: usize = 1_024;
const TECHNICAL_CHECK_IDS: [&str; 15] = [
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxReviewCandidateState {
    Planned,
    RuntimeFailed,
    RuntimeCancelled,
    GeneratedPendingTechnical,
    TechnicalRejected,
    AwaitingHumanReview,
    HumanReviewed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxTechnicalCheckStatus {
    Passed,
    Failed,
    NotApplicable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxTechnicalFailureCode {
    RuntimeFailed,
    RuntimeCancelled,
    ArtifactMissing,
    ArtifactPathInvalid,
    ArtifactHashMismatch,
    MasteringAuditMismatch,
    FormatInvalid,
    SampleRateInvalid,
    SampleWidthInvalid,
    ChannelInvalid,
    DurationOutOfTolerance,
    SilentOrNearSilent,
    ClippingDetected,
    PeakOutOfRange,
    LoudnessOutOfRange,
    NonFiniteMetric,
    DuplicateAudio,
    TailDiscontinuity,
    LoopBoundaryDiscontinuity,
    LoopEnergyDrift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxHumanRejectionCode {
    NoiseWithoutEvent,
    PiercingOrHarsh,
    WrongEvent,
    WrongTemporalShape,
    WrongMaterialOrScale,
    UnwantedImpact,
    UnwantedMusicOrRhythm,
    RepetitionOrLoopArtifact,
    MuddyOrIndistinct,
    MasteringDegradedSource,
    OtherDescribed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxCommercialReadiness {
    NotReady,
    SourceDevelopmentUsable,
    CommercialCandidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxPreferredVariant {
    A,
    B,
    NoPreference,
    BothUnusable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxReviewBatchStatus {
    Incomplete,
    AwaitingHumanReview,
    ReviewCompleteWithFailures,
    ReviewComplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxBlindVariantKind {
    Raw,
    Mastered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxTechnicalQaPolicyV1 {
    pub schema_version: String,
    pub policy_id: String,
    pub sample_rate_hz: u32,
    pub sample_width_bits: u16,
    pub allowed_channels: Vec<u16>,
    pub duration_tolerance_ms: u32,
    pub near_silence_rms_dbfs_milli: i32,
    pub maximum_clipped_sample_ratio_ppm: u32,
    pub minimum_peak_dbfs_milli: i32,
    pub maximum_peak_dbfs_milli: i32,
    pub minimum_loudness_dbfs_milli: i32,
    pub maximum_loudness_dbfs_milli: i32,
    pub one_shot_tail_rms_dbfs_milli: i32,
    pub loop_boundary_rms_dbfs_milli: i32,
    pub loop_energy_drift_db_milli: i32,
    pub duplicate_fingerprint_blocks: u16,
}

impl SfxTechnicalQaPolicyV1 {
    /// Validates and fingerprints a frozen technical-QA policy.
    ///
    /// # Errors
    ///
    /// Returns a strict contract error when a threshold or identity is malformed.
    pub fn validate(&self) -> Result<(), SfxCandidateReviewError> {
        if self.schema_version != SFX_REVIEW_SCHEMA_VERSION
            || self.sample_rate_hz != 48_000
            || self.sample_width_bits != 24
            || self.allowed_channels != [1, 2]
            || self.duration_tolerance_ms > 2_000
            || self.maximum_clipped_sample_ratio_ppm > 1_000_000
            || self.duplicate_fingerprint_blocks == 0
            || self.duplicate_fingerprint_blocks > 256
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "policy",
                "technical QA policy constants are invalid",
            ));
        }
        validate_id("policy.policyId", &self.policy_id)?;
        for (field, value) in [
            ("nearSilenceRmsDbfsMilli", self.near_silence_rms_dbfs_milli),
            ("minimumPeakDbfsMilli", self.minimum_peak_dbfs_milli),
            ("maximumPeakDbfsMilli", self.maximum_peak_dbfs_milli),
            ("minimumLoudnessDbfsMilli", self.minimum_loudness_dbfs_milli),
            ("maximumLoudnessDbfsMilli", self.maximum_loudness_dbfs_milli),
            ("oneShotTailRmsDbfsMilli", self.one_shot_tail_rms_dbfs_milli),
            (
                "loopBoundaryRmsDbfsMilli",
                self.loop_boundary_rms_dbfs_milli,
            ),
            ("loopEnergyDriftDbMilli", self.loop_energy_drift_db_milli),
        ] {
            if !(-120_000..=12_000).contains(&value) {
                return Err(review_error(
                    SfxCandidateReviewErrorCode::ContractInvalid,
                    "policy",
                    format!("{field} is outside the bounded dB range"),
                ));
            }
        }
        if self.minimum_peak_dbfs_milli > self.maximum_peak_dbfs_milli
            || self.minimum_loudness_dbfs_milli > self.maximum_loudness_dbfs_milli
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "policy",
                "technical QA minimum thresholds must not exceed maximum thresholds",
            ));
        }
        Ok(())
    }

    /// Returns the canonical SHA-256 of the complete policy.
    ///
    /// # Errors
    ///
    /// Returns a contract error if canonical serialization fails.
    pub fn sha256(&self) -> Result<String, SfxCandidateReviewError> {
        self.validate()?;
        hash(self, "policy")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxTechnicalCheckV1 {
    pub check_id: String,
    pub status: SfxTechnicalCheckStatus,
    pub failure_code: Option<SfxTechnicalFailureCode>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxTechnicalQaMetricsV1 {
    pub duration_ms: u32,
    pub peak_dbfs_milli: i32,
    pub rms_dbfs_milli: i32,
    pub clipped_sample_ratio_ppm: u32,
    pub tail_rms_dbfs_milli: i32,
    pub loop_boundary_rms_dbfs_milli: Option<i32>,
    pub loop_energy_drift_db_milli: Option<i32>,
    pub perceptual_fingerprint_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteringMetricsFixedV1 {
    pub peak_dbfs_milli: i32,
    pub rms_dbfs_milli: i32,
    pub sub_bass_ratio_ppm: u32,
    pub body_ratio_ppm: u32,
    pub presence_ratio_ppm: u32,
    pub harsh_band_ratio_ppm: u32,
    pub harsh_center_hz_milli: u64,
    pub dominant_frequency_hz_milli: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxManagedArtifactRefV1 {
    pub relative_path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteredArtifactRefV1 {
    pub relative_path: String,
    pub sha256: String,
    pub bytes: u64,
    pub frames: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxReviewArtifactClosureV1 {
    pub raw: SfxManagedArtifactRefV1,
    pub mastered: SfxMasteredArtifactRefV1,
    pub audit: SfxManagedArtifactRefV1,
    pub mastering_policy_version: String,
    pub mastering_profile: SfxMasteringProfile,
    pub mastering_profile_fingerprint_sha256: String,
    pub raw_metrics: SfxMasteringMetricsFixedV1,
    pub final_metrics: SfxMasteringMetricsFixedV1,
    pub action_count: u32,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxTechnicalQaAssessmentV1 {
    pub schema_version: String,
    pub policy_id: String,
    pub policy_sha256: String,
    pub candidate_fingerprint_sha256: String,
    pub checks: Vec<SfxTechnicalCheckV1>,
    pub failure_codes: Vec<SfxTechnicalFailureCode>,
    pub passed: bool,
    pub metrics: Option<SfxTechnicalQaMetricsV1>,
    pub artifact_closure: Option<SfxReviewArtifactClosureV1>,
    pub assessment_sha256: String,
}

#[derive(Debug, Clone)]
pub struct SfxTechnicalQaInputV1 {
    pub candidate_fingerprint_sha256: String,
    pub target_duration_ms: u32,
    pub loop_expected: bool,
    pub job_id: String,
    pub result: JobResult,
    pub existing_mastered_sha256: Vec<String>,
    pub existing_perceptual_fingerprint_sha256: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxTechnicalQaFailure {
    pub code: String,
    pub message: String,
}

impl SfxTechnicalQaFailure {
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl Display for SfxTechnicalQaFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SfxTechnicalQaFailure {}

pub trait SfxTechnicalQaPort: Send + Sync {
    /// Reads and evaluates an already-generated SFX artifact set without modifying it.
    ///
    /// # Errors
    ///
    /// Returns an analyzer failure. Technical rejection is represented inside a successful
    /// assessment and must never be converted into an implicit pass.
    fn assess(
        &self,
        input: &SfxTechnicalQaInputV1,
    ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxReviewArtifactReadFailure {
    pub code: String,
    pub message: String,
}

impl Display for SfxReviewArtifactReadFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SfxReviewArtifactReadFailure {}

pub trait SfxReviewArtifactReaderPort: Send + Sync {
    /// Reads a path-safe artifact already bound to the review extension.
    ///
    /// # Errors
    ///
    /// Returns a stable path, hash, size, or I/O failure.
    fn read_verified(
        &self,
        artifact: &SfxManagedArtifactRefV1,
        maximum_bytes: u64,
    ) -> Result<Vec<u8>, SfxReviewArtifactReadFailure>;
}

pub trait SfxReviewClock: Send + Sync {
    fn now_rfc3339(&self) -> String;
}

#[derive(Debug, Default)]
pub struct SystemSfxReviewClock;

impl SfxReviewClock for SystemSfxReviewClock {
    fn now_rfc3339(&self) -> String {
        current_timestamp()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxBlindVariantV1 {
    pub label: String,
    pub artifact_sha256: String,
    pub artifact_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxBlindReviewSlotV1 {
    pub slot_id: String,
    pub loop_expected: bool,
    pub variant_a: SfxBlindVariantV1,
    pub variant_b: SfxBlindVariantV1,
    pub candidate_fingerprint_sha256: String,
    pub technical_assessment_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxBlindReviewPackageV1 {
    pub schema_version: String,
    pub package_id: String,
    pub package_sha256: String,
    pub policy_id: String,
    pub policy_sha256: String,
    pub request_id: String,
    pub request_fingerprint_sha256: String,
    pub slots: Vec<SfxBlindReviewSlotV1>,
    pub human_review_required: bool,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxBlindAnswerKeyEntryV1 {
    slot_id: String,
    candidate_fingerprint_sha256: String,
    variant_a_kind: SfxBlindVariantKind,
    variant_b_kind: SfxBlindVariantKind,
    variant_a_artifact: SfxManagedArtifactRefV1,
    variant_b_artifact: SfxManagedArtifactRefV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxPrivateBlindPackageV1 {
    public: SfxBlindReviewPackageV1,
    answer_key: Vec<SfxBlindAnswerKeyEntryV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxHumanReviewSubmissionV1 {
    pub schema_version: String,
    pub review_id: String,
    pub revision: u32,
    pub reviewer_kind: String,
    pub reviewer_id: String,
    pub package_id: String,
    pub package_sha256: String,
    pub slot_id: String,
    pub candidate_fingerprint_sha256: String,
    pub variant_a_sha256: String,
    pub variant_b_sha256: String,
    pub recognizable_event: bool,
    pub matches_design_spec: bool,
    pub pleasant_and_safe: bool,
    pub usable_as_layer: bool,
    pub usable_as_finished_effect: bool,
    pub commercial_readiness: SfxCommercialReadiness,
    pub preferred_variant: SfxPreferredVariant,
    pub rejection_codes: Vec<SfxHumanRejectionCode>,
    pub notes: String,
    pub supersedes_review_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxHumanReviewRevisionV1 {
    pub submission: SfxHumanReviewSubmissionV1,
    pub submission_sha256: String,
    pub created_at: String,
    pub human_passed: bool,
    pub review_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxReviewCandidateRecordV1 {
    candidate_index: u8,
    loop_expected: bool,
    candidate_fingerprint_sha256: String,
    prompt_plan_sha256: String,
    capability_sha256: String,
    job_id: String,
    state: SfxReviewCandidateState,
    terminal_error_code: Option<String>,
    technical_assessment: Option<SfxTechnicalQaAssessmentV1>,
    artifact_closure: Option<SfxReviewArtifactClosureV1>,
    reviews: Vec<SfxHumanReviewRevisionV1>,
    current_review_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxReviewBatchSummaryV1 {
    pub expected_candidate_count: u8,
    pub observed_candidate_count: u8,
    pub runtime_failure_count: u8,
    pub runtime_cancelled_count: u8,
    pub generated_count: u8,
    pub technical_pass_count: u8,
    pub technical_rejection_count: u8,
    pub human_reviewed_count: u8,
    pub human_pass_count: u8,
    pub human_fail_count: u8,
    pub severe_failure_count: u8,
    pub machine_false_reassurance_count: u8,
    pub duplicate_count: u8,
    pub awaiting_human_review_count: u8,
    pub status: SfxReviewBatchStatus,
    pub qualification_granted: bool,
    pub summary_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxReviewBatchRecordV1 {
    request_id: String,
    request_fingerprint_sha256: String,
    intent_id: String,
    intent_sha256: String,
    category: SfxCategory,
    expected_candidate_count: u8,
    candidates: Vec<SfxReviewCandidateRecordV1>,
    blind_package: Option<SfxPrivateBlindPackageV1>,
    summary: SfxReviewBatchSummaryV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SfxReviewEventKind {
    BatchSynchronized,
    HumanReviewAppended,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxReviewEventV1 {
    event_id: String,
    sequence: u32,
    kind: SfxReviewEventKind,
    request_id: String,
    candidate_fingerprint_sha256: Option<String>,
    review_sha256: Option<String>,
    created_at: String,
    previous_event_sha256: Option<String>,
    event_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SfxCandidateReviewExtensionV1 {
    schema_version: String,
    policy_id: String,
    policy_sha256: String,
    batches: BTreeMap<String, SfxReviewBatchRecordV1>,
    events: Vec<SfxReviewEventV1>,
    event_count: u32,
    event_head_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxReviewCandidateProjectionV1 {
    pub blind_slot_id: Option<String>,
    pub state: SfxReviewCandidateState,
    pub terminal_error_code: Option<String>,
    pub technical_failure_codes: Vec<SfxTechnicalFailureCode>,
    pub technical_assessment_sha256: Option<String>,
    pub human_review_sha256: Option<String>,
    pub human_review_revision_count: u32,
    pub source_development_disposition: String,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxReviewBatchProjectionV1 {
    pub schema_version: String,
    pub request_id: String,
    pub category: SfxCategory,
    pub summary: SfxReviewBatchSummaryV1,
    pub candidates: Vec<SfxReviewCandidateProjectionV1>,
    pub package: Option<SfxBlindReviewPackageV1>,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxReviewAudioPayloadV1 {
    pub token: String,
    pub mime_type: String,
    pub sha256: String,
    pub bytes: Vec<u8>,
}

/// The artifact in a reviewed raw/mastered pair selected as a post-production source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxReviewedArtifactKind {
    Raw,
    Mastered,
}

/// The intended use controls which explicit human-review capability is required.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxReviewedSourcePurpose {
    Layer,
    FinishedEffect,
}

/// Trusted internal projection used by Batch 4. Every field is reloaded from the authoritative
/// generation and review extensions instead of being accepted from a post-production command.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxReviewedSourceProjectionV1 {
    pub schema_version: String,
    pub request_id: String,
    pub request_fingerprint_sha256: String,
    pub intent: crate::SfxProductionIntentV1,
    pub intent_sha256: String,
    pub candidate_fingerprint_sha256: String,
    pub technical_assessment_sha256: String,
    pub human_review_sha256: String,
    pub artifact_kind: SfxReviewedArtifactKind,
    pub artifact: SfxManagedArtifactRefV1,
    pub artifact_closure: SfxReviewArtifactClosureV1,
    pub purpose: SfxReviewedSourcePurpose,
    pub qualification_granted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxCandidateReviewErrorCode {
    ContractInvalid,
    BatchNotFound,
    BatchIncomplete,
    TechnicalQaFailed,
    Storage,
    Conflict,
    StalePackage,
    Tamper,
    ReviewerInvalid,
    ReviewInvalid,
    ArtifactInvalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxCandidateReviewError {
    pub code: SfxCandidateReviewErrorCode,
    pub field: &'static str,
    pub message: String,
}

impl SfxCandidateReviewError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self.code {
            SfxCandidateReviewErrorCode::ContractInvalid => "SFX_REVIEW_CONTRACT_INVALID",
            SfxCandidateReviewErrorCode::BatchNotFound => "SFX_REVIEW_BATCH_NOT_FOUND",
            SfxCandidateReviewErrorCode::BatchIncomplete => "SFX_REVIEW_BATCH_INCOMPLETE",
            SfxCandidateReviewErrorCode::TechnicalQaFailed => "SFX_TECHNICAL_QA_FAILED",
            SfxCandidateReviewErrorCode::Storage => "SFX_REVIEW_STORAGE",
            SfxCandidateReviewErrorCode::Conflict => "SFX_REVIEW_CONFLICT",
            SfxCandidateReviewErrorCode::StalePackage => "SFX_REVIEW_STALE_PACKAGE",
            SfxCandidateReviewErrorCode::Tamper => "SFX_REVIEW_TAMPER",
            SfxCandidateReviewErrorCode::ReviewerInvalid => "SFX_REVIEWER_INVALID",
            SfxCandidateReviewErrorCode::ReviewInvalid => "SFX_HUMAN_REVIEW_INVALID",
            SfxCandidateReviewErrorCode::ArtifactInvalid => "SFX_REVIEW_ARTIFACT_INVALID",
        }
    }
}

impl Display for SfxCandidateReviewError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for SfxCandidateReviewError {}

#[derive(Clone)]
pub struct SfxCandidateReviewService {
    generation: GenerationService,
    store: Arc<dyn ProjectDocumentStorePort>,
    qa: Arc<dyn SfxTechnicalQaPort>,
    artifact_reader: Arc<dyn SfxReviewArtifactReaderPort>,
    policy: SfxTechnicalQaPolicyV1,
    policy_sha256: String,
    clock: Arc<dyn SfxReviewClock>,
}

impl std::fmt::Debug for SfxCandidateReviewService {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SfxCandidateReviewService")
            .field("policy_id", &self.policy.policy_id)
            .field("policy_sha256", &self.policy_sha256)
            .finish_non_exhaustive()
    }
}

impl SfxCandidateReviewService {
    /// Creates the application-owned SFX review use case.
    ///
    /// # Errors
    ///
    /// Returns a contract error when the injected policy is invalid.
    pub fn new(
        generation: GenerationService,
        store: Arc<dyn ProjectDocumentStorePort>,
        qa: Arc<dyn SfxTechnicalQaPort>,
        artifact_reader: Arc<dyn SfxReviewArtifactReaderPort>,
        policy: SfxTechnicalQaPolicyV1,
        clock: Arc<dyn SfxReviewClock>,
    ) -> Result<Self, SfxCandidateReviewError> {
        let policy_sha256 = policy.sha256()?;
        Ok(Self {
            generation,
            store,
            qa,
            artifact_reader,
            policy,
            policy_sha256,
            clock,
        })
    }

    /// Resolves one current, human-approved source for the Batch 4 post-production chain.
    ///
    /// This method deliberately accepts only identities and the requested raw/mastered kind. All
    /// review facts and artifact hashes are reloaded from the durable ProjectDocument, and the
    /// matching generation-ledger projection is rechecked on every call (including after restart).
    ///
    /// # Errors
    ///
    /// Returns a typed stale/tamper/review error when the candidate is absent, no longer current,
    /// not technically safe, not explicitly human-approved for the requested purpose, or when the
    /// selected artifact contradicts the blind A/B preference.
    pub fn resolve_postproduction_source(
        &self,
        request_id: &str,
        candidate_fingerprint_sha256: &str,
        artifact_kind: SfxReviewedArtifactKind,
        purpose: SfxReviewedSourcePurpose,
    ) -> Result<SfxReviewedSourceProjectionV1, SfxCandidateReviewError> {
        validate_id("requestId", request_id)?;
        validate_sha256("candidateFingerprintSha256", candidate_fingerprint_sha256)?;
        let source_jobs = self
            .generation
            .project_sfx_production_review_batch(request_id)
            .map_err(|error| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchIncomplete,
                    "generation",
                    error.to_string(),
                )
            })?
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchNotFound,
                    "requestId",
                    "SFX production batch does not exist in the generation ledger",
                )
            })?;
        let source_job = source_jobs
            .iter()
            .find(|candidate| {
                candidate.candidate_fingerprint_sha256 == candidate_fingerprint_sha256
            })
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchNotFound,
                    "candidateFingerprintSha256",
                    "candidate does not belong to the authoritative generation batch",
                )
            })?;

        let current = self.store.load().map_err(storage_error)?;
        let extension = decode_extension(current.document())?;
        let batch = extension.batches.get(request_id).ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::BatchNotFound,
                "requestId",
                "SFX review batch does not exist",
            )
        })?;
        if batch.request_fingerprint_sha256 != source_job.request_fingerprint_sha256
            || batch.intent_id != source_job.intent_id
            || batch.intent_sha256 != source_job.intent_sha256
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "source",
                "review batch no longer matches the authoritative generation batch",
            ));
        }
        let candidate = batch
            .candidates
            .iter()
            .find(|candidate| {
                candidate.candidate_fingerprint_sha256 == candidate_fingerprint_sha256
            })
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchNotFound,
                    "candidateFingerprintSha256",
                    "candidate does not belong to the durable review batch",
                )
            })?;
        if candidate.job_id != source_job.job_id.as_str()
            || candidate.prompt_plan_sha256 != source_job.prompt_plan_sha256
            || candidate.capability_sha256 != source_job.capability_sha256
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "source",
                "review candidate no longer matches its generation-ledger identity",
            ));
        }
        let assessment = candidate.technical_assessment.as_ref().ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::ReviewInvalid,
                "technicalAssessment",
                "post-production requires a completed technical assessment",
            )
        })?;
        if !assessment.passed || candidate.state != SfxReviewCandidateState::HumanReviewed {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ReviewInvalid,
                "technicalAssessment",
                "post-production requires technical pass and a current human review",
            ));
        }
        let closure = candidate.artifact_closure.as_ref().ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "artifactClosure",
                "reviewed candidate is missing its immutable artifact closure",
            )
        })?;
        if assessment.artifact_closure.as_ref() != Some(closure) {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "artifactClosure",
                "candidate and technical assessment artifact closures differ",
            ));
        }
        let review_sha256 = candidate.current_review_sha256.as_ref().ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::ReviewInvalid,
                "humanReview",
                "post-production requires a current human review",
            )
        })?;
        let review = candidate
            .reviews
            .iter()
            .find(|review| &review.review_sha256 == review_sha256)
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::Tamper,
                    "humanReview",
                    "current human review pointer is unresolved",
                )
            })?;
        let submission = &review.submission;
        let common_eligibility = submission.recognizable_event
            && submission.matches_design_spec
            && submission.pleasant_and_safe;
        let purpose_eligible = match purpose {
            SfxReviewedSourcePurpose::Layer => submission.usable_as_layer,
            SfxReviewedSourcePurpose::FinishedEffect => submission.usable_as_finished_effect,
        };
        if !common_eligibility
            || !purpose_eligible
            || submission.preferred_variant == SfxPreferredVariant::BothUnusable
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ReviewInvalid,
                "humanReview",
                "current human review does not explicitly approve this post-production purpose",
            ));
        }
        let package = batch.blind_package.as_ref().ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "blindPackage",
                "reviewed candidate is missing its private blind package",
            )
        })?;
        let answer = package
            .answer_key
            .iter()
            .find(|entry| entry.slot_id == submission.slot_id)
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::Tamper,
                    "blindPackage",
                    "human review slot has no private answer binding",
                )
            })?;
        let preferred_kind = match submission.preferred_variant {
            SfxPreferredVariant::A => Some(answer.variant_a_kind),
            SfxPreferredVariant::B => Some(answer.variant_b_kind),
            SfxPreferredVariant::NoPreference => None,
            SfxPreferredVariant::BothUnusable => unreachable!("rejected above"),
        };
        let selected_blind_kind = match artifact_kind {
            SfxReviewedArtifactKind::Raw => SfxBlindVariantKind::Raw,
            SfxReviewedArtifactKind::Mastered => SfxBlindVariantKind::Mastered,
        };
        if preferred_kind.is_some_and(|preferred| preferred != selected_blind_kind) {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ReviewInvalid,
                "artifactKind",
                "selected source contradicts the human review's preferred A/B artifact",
            ));
        }
        let artifact = match artifact_kind {
            SfxReviewedArtifactKind::Raw => closure.raw.clone(),
            SfxReviewedArtifactKind::Mastered => SfxManagedArtifactRefV1 {
                relative_path: closure.mastered.relative_path.clone(),
                sha256: closure.mastered.sha256.clone(),
            },
        };
        Ok(SfxReviewedSourceProjectionV1 {
            schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
            request_id: batch.request_id.clone(),
            request_fingerprint_sha256: batch.request_fingerprint_sha256.clone(),
            intent: source_job.intent.clone(),
            intent_sha256: batch.intent_sha256.clone(),
            candidate_fingerprint_sha256: candidate_fingerprint_sha256.to_owned(),
            technical_assessment_sha256: assessment.assessment_sha256.clone(),
            human_review_sha256: review.review_sha256.clone(),
            artifact_kind,
            artifact,
            artifact_closure: closure.clone(),
            purpose,
            qualification_granted: false,
        })
    }

    /// Synchronizes one exact production batch from the generation ledger into the review SSOT.
    ///
    /// # Errors
    ///
    /// Returns a typed ledger, technical-analysis, closure, conflict, or persistence error.
    pub fn sync_batch(
        &self,
        request_id: &str,
    ) -> Result<SfxReviewBatchProjectionV1, SfxCandidateReviewError> {
        validate_id("requestId", request_id)?;
        let source = self
            .generation
            .project_sfx_production_review_batch(request_id)
            .map_err(|error| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchIncomplete,
                    "generation",
                    error.to_string(),
                )
            })?
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchNotFound,
                    "requestId",
                    "no durable SFX production batch exists for this request",
                )
            })?;
        let created_at = self.clock.now_rfc3339();
        validate_timestamp(&created_at)?;
        let mut current = self.store.load().map_err(storage_error)?;
        for _ in 0..REVIEW_CAS_RETRY_LIMIT {
            let mut extension =
                extension_or_new(current.document(), &self.policy, &self.policy_sha256)?;
            require_policy_identity(&extension, &self.policy, &self.policy_sha256)?;
            let existing = extension.batches.get(request_id).cloned();
            let next_batch = self.build_synchronized_batch(&source, existing.as_ref())?;
            if existing.as_ref() == Some(&next_batch) {
                return project_batch(&next_batch);
            }
            extension
                .batches
                .insert(request_id.to_owned(), next_batch.clone());
            append_event(
                &mut extension,
                SfxReviewEventKind::BatchSynchronized,
                request_id,
                None,
                None,
                &created_at,
            )?;
            let expected = current.revision();
            let mut document = current.document().clone();
            set_extension(&mut document, &extension, &created_at)?;
            match self
                .store
                .compare_and_swap(
                    expected,
                    &ValidatedProjectDocument::new(document).map_err(storage_error)?,
                )
                .map_err(storage_error)?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => {
                    return project_batch(&next_batch);
                }
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => {
                    current = latest;
                }
            }
        }
        Err(review_error(
            SfxCandidateReviewErrorCode::Conflict,
            "projectRevision",
            "review synchronization conflicted after the bounded CAS retry budget",
        ))
    }

    /// Lists every durable SFX review batch without exposing private answer keys or paths.
    ///
    /// # Errors
    ///
    /// Returns a strict extension or storage error.
    pub fn list_batches(&self) -> Result<Vec<SfxReviewBatchProjectionV1>, SfxCandidateReviewError> {
        let document = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(document.document(), &self.policy, &self.policy_sha256)?;
        require_policy_identity(&extension, &self.policy, &self.policy_sha256)?;
        extension.batches.values().map(project_batch).collect()
    }

    /// Gets one durable SFX review batch.
    ///
    /// # Errors
    ///
    /// Returns a not-found, strict extension, or storage error.
    pub fn get_batch(
        &self,
        request_id: &str,
    ) -> Result<SfxReviewBatchProjectionV1, SfxCandidateReviewError> {
        validate_id("requestId", request_id)?;
        let document = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(document.document(), &self.policy, &self.policy_sha256)?;
        require_policy_identity(&extension, &self.policy, &self.policy_sha256)?;
        project_batch(extension.batches.get(request_id).ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::BatchNotFound,
                "requestId",
                "SFX review batch was not found",
            )
        })?)
    }

    /// Returns one public blind package. The private answer key remains in ProjectDocument.
    ///
    /// # Errors
    ///
    /// Returns a not-found, stale, strict extension, or storage error.
    pub fn get_blind_package(
        &self,
        request_id: &str,
    ) -> Result<SfxBlindReviewPackageV1, SfxCandidateReviewError> {
        let document = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(document.document(), &self.policy, &self.policy_sha256)?;
        require_policy_identity(&extension, &self.policy, &self.policy_sha256)?;
        extension
            .batches
            .get(request_id)
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchNotFound,
                    "requestId",
                    "SFX review batch was not found",
                )
            })?
            .blind_package
            .as_ref()
            .map(|package| package.public.clone())
            .ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::BatchIncomplete,
                    "package",
                    "the batch has no technical-pass candidates available for blind review",
                )
            })
    }

    /// Reads one opaque, package-bound WAV token for Desktop playback.
    ///
    /// # Errors
    ///
    /// Returns a stale/tampered token, path/hash/size, or storage error.
    pub fn read_audio(
        &self,
        package_sha256: &str,
        token: &str,
    ) -> Result<SfxReviewAudioPayloadV1, SfxCandidateReviewError> {
        validate_sha256("packageSha256", package_sha256)?;
        validate_token("token", token)?;
        let document = self.store.load().map_err(storage_error)?;
        let extension = extension_or_new(document.document(), &self.policy, &self.policy_sha256)?;
        require_policy_identity(&extension, &self.policy, &self.policy_sha256)?;
        let mut resolved = None;
        for batch in extension.batches.values() {
            let Some(package) = &batch.blind_package else {
                continue;
            };
            if package.public.package_sha256 != package_sha256 {
                continue;
            }
            for (slot, answer) in package.public.slots.iter().zip(&package.answer_key) {
                for (variant, artifact) in [
                    (&slot.variant_a, &answer.variant_a_artifact),
                    (&slot.variant_b, &answer.variant_b_artifact),
                ] {
                    if variant.artifact_token == token && variant.artifact_sha256 == artifact.sha256
                    {
                        resolved = Some((variant.clone(), artifact.clone()));
                    }
                }
            }
        }
        let (variant, artifact) = resolved.ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "token",
                "artifact token is not bound to the supplied current blind package",
            )
        })?;
        let bytes = self
            .artifact_reader
            .read_verified(&artifact, 40 * 1024 * 1024)
            .map_err(|failure| {
                review_error(
                    SfxCandidateReviewErrorCode::ArtifactInvalid,
                    "artifact",
                    format!("{}: {}", failure.code, failure.message),
                )
            })?;
        Ok(SfxReviewAudioPayloadV1 {
            token: token.to_owned(),
            mime_type: "audio/wav".to_owned(),
            sha256: variant.artifact_sha256,
            bytes,
        })
    }

    /// Appends one explicit human review revision in the same CAS as its event/current pointer
    /// and summary update.
    ///
    /// # Errors
    ///
    /// Returns a reviewer, field, stale package, tamper, conflict, or storage error.
    pub fn submit_human_review(
        &self,
        submission: SfxHumanReviewSubmissionV1,
    ) -> Result<SfxReviewBatchProjectionV1, SfxCandidateReviewError> {
        validate_human_submission(&submission)?;
        let submission_sha256 = hash(&submission, "submission")?;
        let created_at = self.clock.now_rfc3339();
        validate_timestamp(&created_at)?;
        let mut current = self.store.load().map_err(storage_error)?;
        for _ in 0..REVIEW_CAS_RETRY_LIMIT {
            let mut extension =
                extension_or_new(current.document(), &self.policy, &self.policy_sha256)?;
            require_policy_identity(&extension, &self.policy, &self.policy_sha256)?;
            let request_id = extension
                .batches
                .iter()
                .find_map(|(request_id, batch)| {
                    batch.blind_package.as_ref().and_then(|package| {
                        (package.public.package_id == submission.package_id)
                            .then(|| request_id.clone())
                    })
                })
                .ok_or_else(|| {
                    review_error(
                        SfxCandidateReviewErrorCode::StalePackage,
                        "packageId",
                        "blind package is missing or no longer current",
                    )
                })?;
            let batch = extension
                .batches
                .get_mut(&request_id)
                .expect("located batch remains present");
            let package = batch.blind_package.as_ref().ok_or_else(|| {
                review_error(
                    SfxCandidateReviewErrorCode::StalePackage,
                    "package",
                    "blind package is no longer available",
                )
            })?;
            validate_submission_package_binding(&submission, package)?;
            if let Some(existing) = batch
                .candidates
                .iter()
                .flat_map(|candidate| &candidate.reviews)
                .find(|review| review.submission.review_id == submission.review_id)
            {
                if existing.submission_sha256 == submission_sha256 {
                    return project_batch(batch);
                }
                return Err(review_error(
                    SfxCandidateReviewErrorCode::Conflict,
                    "reviewId",
                    "review id is already bound to different content",
                ));
            }
            let candidate = batch
                .candidates
                .iter_mut()
                .find(|candidate| {
                    candidate.candidate_fingerprint_sha256
                        == submission.candidate_fingerprint_sha256
                })
                .ok_or_else(|| {
                    review_error(
                        SfxCandidateReviewErrorCode::Tamper,
                        "candidateFingerprintSha256",
                        "candidate is not bound to the supplied blind package",
                    )
                })?;
            require_review_revision_parent(candidate, &submission)?;
            let human_passed = human_passed(&submission);
            let mut revision = SfxHumanReviewRevisionV1 {
                submission: submission.clone(),
                submission_sha256: submission_sha256.clone(),
                created_at: created_at.clone(),
                human_passed,
                review_sha256: String::new(),
            };
            revision.review_sha256 = review_revision_sha256(&revision)?;
            candidate.current_review_sha256 = Some(revision.review_sha256.clone());
            candidate.reviews.push(revision.clone());
            candidate.state = SfxReviewCandidateState::HumanReviewed;
            batch.summary = recompute_summary(batch)?;
            append_event(
                &mut extension,
                SfxReviewEventKind::HumanReviewAppended,
                &request_id,
                Some(&revision.submission.candidate_fingerprint_sha256),
                Some(&revision.review_sha256),
                &created_at,
            )?;
            let next_batch = extension
                .batches
                .get(&request_id)
                .expect("mutated batch remains present")
                .clone();
            let expected = current.revision();
            let mut document = current.document().clone();
            set_extension(&mut document, &extension, &created_at)?;
            match self
                .store
                .compare_and_swap(
                    expected,
                    &ValidatedProjectDocument::new(document).map_err(storage_error)?,
                )
                .map_err(storage_error)?
            {
                ProjectDocumentStoreCasOutcome::Applied { .. } => {
                    return project_batch(&next_batch);
                }
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => {
                    current = latest;
                }
            }
        }
        Err(review_error(
            SfxCandidateReviewErrorCode::Conflict,
            "projectRevision",
            "human review conflicted after the bounded CAS retry budget",
        ))
    }

    fn build_synchronized_batch(
        &self,
        source: &[crate::generation::SfxProductionReviewJobProjectionV1],
        existing: Option<&SfxReviewBatchRecordV1>,
    ) -> Result<SfxReviewBatchRecordV1, SfxCandidateReviewError> {
        let first = source.first().ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::BatchIncomplete,
                "generation",
                "production batch is empty",
            )
        })?;
        if source.len() != usize::from(first.candidate_count)
            || source.iter().any(|candidate| {
                candidate.request_id != first.request_id
                    || candidate.request_fingerprint_sha256 != first.request_fingerprint_sha256
                    || candidate.intent_id != first.intent_id
                    || candidate.intent_sha256 != first.intent_sha256
                    || candidate.category != first.category
                    || candidate.candidate_count != first.candidate_count
            })
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::BatchIncomplete,
                "generation",
                "production candidates do not form one exact immutable batch",
            ));
        }
        let mut exact_hashes = Vec::new();
        let mut perceptual_hashes = Vec::new();
        let mut candidates = Vec::with_capacity(source.len());
        for item in source {
            let old = existing.and_then(|batch| {
                batch.candidates.iter().find(|candidate| {
                    candidate.candidate_fingerprint_sha256 == item.candidate_fingerprint_sha256
                })
            });
            let (state, terminal_error_code, assessment, closure) = match item.state.status {
                JobStatus::Queued | JobStatus::Running => {
                    (SfxReviewCandidateState::Planned, None, None, None)
                }
                JobStatus::Failed => (
                    SfxReviewCandidateState::RuntimeFailed,
                    item.state.error.as_ref().map(|error| error.code.clone()),
                    None,
                    None,
                ),
                JobStatus::Cancelled => (
                    SfxReviewCandidateState::RuntimeCancelled,
                    Some("JOB_CANCELLED".to_owned()),
                    None,
                    None,
                ),
                JobStatus::Succeeded => {
                    let result = item.state.result.clone().ok_or_else(|| {
                        review_error(
                            SfxCandidateReviewErrorCode::BatchIncomplete,
                            "generation.result",
                            "succeeded SFX production job is missing its result",
                        )
                    })?;
                    let assessment = self
                        .qa
                        .assess(&SfxTechnicalQaInputV1 {
                            candidate_fingerprint_sha256: item.candidate_fingerprint_sha256.clone(),
                            target_duration_ms: item.target_duration_ms,
                            loop_expected: item.loop_expected,
                            job_id: item.job_id.as_str().to_owned(),
                            result: result.clone(),
                            existing_mastered_sha256: exact_hashes.clone(),
                            existing_perceptual_fingerprint_sha256: perceptual_hashes.clone(),
                        })
                        .map_err(|failure| {
                            review_error(
                                SfxCandidateReviewErrorCode::TechnicalQaFailed,
                                "technicalQa",
                                format!("{}: {}", failure.code, failure.message),
                            )
                        })?;
                    validate_assessment(
                        &assessment,
                        &item.candidate_fingerprint_sha256,
                        &self.policy,
                        &self.policy_sha256,
                        item.loop_expected,
                    )?;
                    validate_assessment_against_job_result(&assessment, &result)?;
                    if let Some(metrics) = &assessment.metrics {
                        perceptual_hashes.push(metrics.perceptual_fingerprint_sha256.clone());
                    }
                    if let Some(artifact) = &assessment.artifact_closure {
                        exact_hashes.push(artifact.mastered.sha256.clone());
                    }
                    let state = if assessment.passed {
                        SfxReviewCandidateState::AwaitingHumanReview
                    } else {
                        SfxReviewCandidateState::TechnicalRejected
                    };
                    let closure = assessment.artifact_closure.clone();
                    (state, None, Some(assessment), closure)
                }
            };
            let mut reviews = Vec::new();
            let mut current_review_sha256 = None;
            let mut effective_state = state;
            if let Some(old) = old
                && !old.reviews.is_empty()
            {
                let old_assessment = old
                    .technical_assessment
                    .as_ref()
                    .map(|assessment| assessment.assessment_sha256.as_str());
                let next_assessment = assessment
                    .as_ref()
                    .map(|assessment| assessment.assessment_sha256.as_str());
                if old.job_id != item.job_id.as_str()
                    || old.loop_expected != item.loop_expected
                    || old.prompt_plan_sha256 != item.prompt_plan_sha256
                    || old.capability_sha256 != item.capability_sha256
                    || old_assessment != next_assessment
                    || state != SfxReviewCandidateState::AwaitingHumanReview
                {
                    return Err(review_error(
                        SfxCandidateReviewErrorCode::Tamper,
                        "generation",
                        "reviewed candidate immutable generation or technical facts changed",
                    ));
                }
                reviews = old.reviews.clone();
                current_review_sha256 = old.current_review_sha256.clone();
                effective_state = SfxReviewCandidateState::HumanReviewed;
            }
            candidates.push(SfxReviewCandidateRecordV1 {
                candidate_index: item.candidate_index,
                loop_expected: item.loop_expected,
                candidate_fingerprint_sha256: item.candidate_fingerprint_sha256.clone(),
                prompt_plan_sha256: item.prompt_plan_sha256.clone(),
                capability_sha256: item.capability_sha256.clone(),
                job_id: item.job_id.as_str().to_owned(),
                state: effective_state,
                terminal_error_code,
                technical_assessment: assessment,
                artifact_closure: closure,
                reviews,
                current_review_sha256,
            });
        }
        let blind_package = build_blind_package(
            &first.request_id,
            &first.request_fingerprint_sha256,
            &self.policy.policy_id,
            &self.policy_sha256,
            &candidates,
        )?;
        let mut batch = SfxReviewBatchRecordV1 {
            request_id: first.request_id.clone(),
            request_fingerprint_sha256: first.request_fingerprint_sha256.clone(),
            intent_id: first.intent_id.clone(),
            intent_sha256: first.intent_sha256.clone(),
            category: first.category,
            expected_candidate_count: first.candidate_count,
            candidates,
            blind_package,
            summary: empty_summary(first.candidate_count),
        };
        batch.summary = recompute_summary(&batch)?;
        Ok(batch)
    }
}

/// Finalizes a technical assessment using the same canonical identity later enforced by the
/// application validator.
///
/// # Errors
///
/// Returns a contract error when the assessment cannot be canonically hashed.
pub fn finalize_sfx_technical_assessment(
    mut assessment: SfxTechnicalQaAssessmentV1,
) -> Result<SfxTechnicalQaAssessmentV1, SfxCandidateReviewError> {
    assessment.assessment_sha256.clear();
    assessment.assessment_sha256 = hash(&assessment, "assessment")?;
    Ok(assessment)
}

/// Validates the reserved `timbre.sfx-review` extension at every ProjectDocument boundary.
///
/// # Errors
///
/// Returns a strict decode or invariant error. Unknown project extensions remain extensible.
pub fn validate_known_sfx_review_extension(
    document: &ProjectDocument,
) -> Result<(), SfxCandidateReviewError> {
    let Some(value) = document.extensions().get(SFX_REVIEW_EXTENSION_KEY) else {
        return Ok(());
    };
    let extension: SfxCandidateReviewExtensionV1 =
        serde_json::from_value(serde_json::to_value(value).map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension",
                format!("encode domain extension value: {error}"),
            )
        })?)
        .map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension",
                format!("decode strict SFX review extension: {error}"),
            )
        })?;
    validate_extension(&extension)
}

/// Revalidates a Batch 4 source binding against the current durable Batch 3 review facts.
/// This is intentionally crate-private so the known post-production extension validator can
/// close cross-extension references at every ProjectDocument persistence boundary.
pub(crate) fn validate_postproduction_source_binding(
    document: &ProjectDocument,
    request_id: &str,
    request_fingerprint_sha256: &str,
    intent_sha256: &str,
    candidate_fingerprint_sha256: &str,
    technical_assessment_sha256: &str,
    human_review_sha256: &str,
    purpose: SfxReviewedSourcePurpose,
    artifact_kind: SfxReviewedArtifactKind,
    artifact_sha256: &str,
) -> Result<(), SfxCandidateReviewError> {
    let extension = decode_extension(document)?;
    let batch = extension.batches.get(request_id).ok_or_else(|| {
        review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source.requestId",
            "post-production source does not resolve to a durable review batch",
        )
    })?;
    if batch.request_fingerprint_sha256 != request_fingerprint_sha256
        || batch.intent_sha256 != intent_sha256
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source",
            "post-production source request or intent binding is stale",
        ));
    }
    let candidate = batch
        .candidates
        .iter()
        .find(|candidate| candidate.candidate_fingerprint_sha256 == candidate_fingerprint_sha256)
        .ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "postproduction.source.candidateFingerprintSha256",
                "post-production source candidate is absent",
            )
        })?;
    let assessment = candidate.technical_assessment.as_ref().ok_or_else(|| {
        review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source.technicalAssessmentSha256",
            "post-production source technical assessment is absent",
        )
    })?;
    let closure = candidate.artifact_closure.as_ref().ok_or_else(|| {
        review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source.artifactSha256",
            "post-production source artifact closure is absent",
        )
    })?;
    if !assessment.passed
        || assessment.assessment_sha256 != technical_assessment_sha256
        || candidate.state != SfxReviewCandidateState::HumanReviewed
        || assessment.artifact_closure.as_ref() != Some(closure)
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source",
            "post-production source no longer has the bound technical pass",
        ));
    }
    let review = candidate
        .reviews
        .iter()
        .find(|review| review.review_sha256 == human_review_sha256)
        .ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "postproduction.source.humanReviewSha256",
                "post-production source human review is absent",
            )
        })?;
    if candidate.current_review_sha256.as_deref() != Some(human_review_sha256) {
        return Err(review_error(
            SfxCandidateReviewErrorCode::StalePackage,
            "postproduction.source.humanReviewSha256",
            "post-production source is bound to a superseded human review",
        ));
    }
    let submission = &review.submission;
    let purpose_eligible = match purpose {
        SfxReviewedSourcePurpose::Layer => submission.usable_as_layer,
        SfxReviewedSourcePurpose::FinishedEffect => submission.usable_as_finished_effect,
    };
    if !submission.recognizable_event
        || !submission.matches_design_spec
        || !submission.pleasant_and_safe
        || !purpose_eligible
        || submission.preferred_variant == SfxPreferredVariant::BothUnusable
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "postproduction.source.humanReviewSha256",
            "current human review no longer approves the requested post-production purpose",
        ));
    }
    let expected_artifact_sha256 = match artifact_kind {
        SfxReviewedArtifactKind::Raw => &closure.raw.sha256,
        SfxReviewedArtifactKind::Mastered => &closure.mastered.sha256,
    };
    if expected_artifact_sha256 != artifact_sha256 {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source.artifactSha256",
            "post-production source artifact hash is substituted",
        ));
    }
    let package = batch.blind_package.as_ref().ok_or_else(|| {
        review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "postproduction.source.humanReviewSha256",
            "post-production source has no private blind package",
        )
    })?;
    let answer = package
        .answer_key
        .iter()
        .find(|entry| entry.slot_id == submission.slot_id)
        .ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "postproduction.source.humanReviewSha256",
                "post-production source review slot is unresolved",
            )
        })?;
    let selected_kind = match artifact_kind {
        SfxReviewedArtifactKind::Raw => SfxBlindVariantKind::Raw,
        SfxReviewedArtifactKind::Mastered => SfxBlindVariantKind::Mastered,
    };
    let preferred_kind = match submission.preferred_variant {
        SfxPreferredVariant::A => Some(answer.variant_a_kind),
        SfxPreferredVariant::B => Some(answer.variant_b_kind),
        SfxPreferredVariant::NoPreference => None,
        SfxPreferredVariant::BothUnusable => unreachable!("rejected above"),
    };
    if preferred_kind.is_some_and(|preferred| preferred != selected_kind) {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "postproduction.source.artifactKind",
            "post-production source contradicts the current human A/B preference",
        ));
    }
    Ok(())
}

fn decode_extension(
    document: &ProjectDocument,
) -> Result<SfxCandidateReviewExtensionV1, SfxCandidateReviewError> {
    let Some(value) = document.extensions().get(SFX_REVIEW_EXTENSION_KEY) else {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "extension",
            "SFX review extension has not been initialized with a policy",
        ));
    };
    let extension: SfxCandidateReviewExtensionV1 =
        serde_json::from_value(serde_json::to_value(value).map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension",
                format!("encode domain extension value: {error}"),
            )
        })?)
        .map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension",
                format!("decode strict SFX review extension: {error}"),
            )
        })?;
    validate_extension(&extension)?;
    Ok(extension)
}

fn extension_or_new(
    document: &ProjectDocument,
    policy: &SfxTechnicalQaPolicyV1,
    policy_sha256: &str,
) -> Result<SfxCandidateReviewExtensionV1, SfxCandidateReviewError> {
    if document.extensions().contains_key(SFX_REVIEW_EXTENSION_KEY) {
        return decode_extension(document);
    }
    Ok(SfxCandidateReviewExtensionV1 {
        schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
        policy_id: policy.policy_id.clone(),
        policy_sha256: policy_sha256.to_owned(),
        batches: BTreeMap::new(),
        events: Vec::new(),
        event_count: 0,
        event_head_sha256: None,
    })
}

fn require_policy_identity(
    extension: &SfxCandidateReviewExtensionV1,
    policy: &SfxTechnicalQaPolicyV1,
    policy_sha256: &str,
) -> Result<(), SfxCandidateReviewError> {
    if extension.policy_id != policy.policy_id || extension.policy_sha256 != policy_sha256 {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Conflict,
            "policy",
            "persisted review policy does not match the injected immutable policy",
        ));
    }
    Ok(())
}

fn set_extension(
    document: &mut ProjectDocument,
    extension: &SfxCandidateReviewExtensionV1,
    timestamp: &str,
) -> Result<(), SfxCandidateReviewError> {
    validate_extension(extension)?;
    let value: ExtensionValue =
        serde_json::from_value(serde_json::to_value(extension).map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension",
                format!("encode SFX review extension: {error}"),
            )
        })?)
        .map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension",
                format!("map SFX review extension into ProjectDocument: {error}"),
            )
        })?;
    document
        .set_extension(SFX_REVIEW_EXTENSION_KEY, value, timestamp)
        .map_err(|error| {
            review_error(
                SfxCandidateReviewErrorCode::Storage,
                "extension",
                error.to_string(),
            )
        })?;
    Ok(())
}

fn validate_extension(
    extension: &SfxCandidateReviewExtensionV1,
) -> Result<(), SfxCandidateReviewError> {
    if extension.schema_version != SFX_REVIEW_SCHEMA_VERSION {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "extension.schemaVersion",
            "unsupported SFX review extension schema version",
        ));
    }
    validate_id("extension.policyId", &extension.policy_id)?;
    validate_sha256("extension.policySha256", &extension.policy_sha256)?;
    if extension.batches.len() > MAX_REVIEW_BATCHES || extension.events.len() > MAX_REVIEW_EVENTS {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "extension",
            "review extension exceeds its bounded collection budget",
        ));
    }
    for (request_id, batch) in &extension.batches {
        if request_id != &batch.request_id {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "extension.batches",
                "batch map key does not match request id",
            ));
        }
        validate_batch(batch, &extension.policy_id, &extension.policy_sha256)?;
    }
    if usize::try_from(extension.event_count).ok() != Some(extension.events.len())
        || extension.event_head_sha256.as_deref()
            != extension
                .events
                .last()
                .map(|event| event.event_sha256.as_str())
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "extension.events",
            "event count or committed head does not match the durable event log",
        ));
    }
    let mut event_ids = HashSet::new();
    let mut previous_event_sha256 = None;
    let mut synchronized_requests = HashSet::new();
    let mut review_event_hashes = HashSet::new();
    for (index, event) in extension.events.iter().enumerate() {
        validate_id("event.eventId", &event.event_id)?;
        validate_id("event.requestId", &event.request_id)?;
        validate_timestamp(&event.created_at)?;
        let expected_sequence = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
        if event.sequence != expected_sequence
            || event.previous_event_sha256 != previous_event_sha256
            || event.event_id != review_event_id(event)?
            || event.event_sha256 != review_event_sha256(event)?
            || !event_ids.insert(&event.event_id)
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "extension.events",
                "event sequence, chain, identity, or canonical hash is invalid",
            ));
        }
        if let Some(value) = &event.candidate_fingerprint_sha256 {
            validate_sha256("event.candidateFingerprintSha256", value)?;
        }
        if let Some(value) = &event.review_sha256 {
            validate_sha256("event.reviewSha256", value)?;
        }
        let batch = extension.batches.get(&event.request_id).ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "event.requestId",
                "event does not resolve to a durable review batch",
            )
        })?;
        match event.kind {
            SfxReviewEventKind::BatchSynchronized => {
                if event.candidate_fingerprint_sha256.is_some() || event.review_sha256.is_some() {
                    return Err(review_error(
                        SfxCandidateReviewErrorCode::Tamper,
                        "event.kind",
                        "batch_synchronized events cannot reference a candidate or review",
                    ));
                }
                synchronized_requests.insert(event.request_id.as_str());
            }
            SfxReviewEventKind::HumanReviewAppended => {
                let candidate_fingerprint = event
                    .candidate_fingerprint_sha256
                    .as_deref()
                    .ok_or_else(|| event_reference_error("candidate fingerprint"))?;
                let review_sha256 = event
                    .review_sha256
                    .as_deref()
                    .ok_or_else(|| event_reference_error("review SHA"))?;
                let review = batch
                    .candidates
                    .iter()
                    .find(|candidate| {
                        candidate.candidate_fingerprint_sha256 == candidate_fingerprint
                    })
                    .and_then(|candidate| {
                        candidate
                            .reviews
                            .iter()
                            .find(|review| review.review_sha256 == review_sha256)
                    })
                    .ok_or_else(|| event_reference_error("durable human review"))?;
                if review.created_at != event.created_at
                    || !review_event_hashes.insert(review_sha256)
                {
                    return Err(event_reference_error(
                        "unique human review with the same trusted timestamp",
                    ));
                }
            }
        }
        previous_event_sha256 = Some(event.event_sha256.clone());
    }
    for (request_id, batch) in &extension.batches {
        if !synchronized_requests.contains(request_id.as_str()) {
            return Err(event_reference_error("batch_synchronized event"));
        }
        for review in batch
            .candidates
            .iter()
            .flat_map(|candidate| candidate.reviews.iter())
        {
            if !review_event_hashes.contains(review.review_sha256.as_str()) {
                return Err(event_reference_error("human_review_appended event"));
            }
        }
    }
    Ok(())
}

fn validate_batch(
    batch: &SfxReviewBatchRecordV1,
    policy_id: &str,
    policy_sha256: &str,
) -> Result<(), SfxCandidateReviewError> {
    validate_id("batch.requestId", &batch.request_id)?;
    validate_id("batch.intentId", &batch.intent_id)?;
    validate_sha256(
        "batch.requestFingerprintSha256",
        &batch.request_fingerprint_sha256,
    )?;
    validate_sha256("batch.intentSha256", &batch.intent_sha256)?;
    if !(2..=8).contains(&batch.expected_candidate_count)
        || batch.candidates.len() != usize::from(batch.expected_candidate_count)
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "batch.candidates",
            "batch must retain the complete bounded two-to-eight candidate denominator",
        ));
    }
    let mut indices = HashSet::new();
    let mut fingerprints = HashSet::new();
    let mut jobs = HashSet::new();
    for candidate in &batch.candidates {
        if candidate.candidate_index == 0
            || candidate.candidate_index > batch.expected_candidate_count
            || !indices.insert(candidate.candidate_index)
            || !fingerprints.insert(&candidate.candidate_fingerprint_sha256)
            || !jobs.insert(&candidate.job_id)
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "batch.candidates",
                "candidate index, fingerprint, and job identities must be unique and bounded",
            ));
        }
        validate_candidate(candidate, policy_id, policy_sha256)?;
    }
    if !(1..=batch.expected_candidate_count).all(|index| indices.contains(&index)) {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "batch.candidates",
            "candidate indices must preserve the complete one-based denominator",
        ));
    }
    if recompute_summary(batch)? != batch.summary {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "batch.summary",
            "stored summary is not the canonical recomputation from candidate records",
        ));
    }
    let expected_package = build_blind_package(
        &batch.request_id,
        &batch.request_fingerprint_sha256,
        policy_id,
        policy_sha256,
        &batch.candidates,
    )?;
    if expected_package != batch.blind_package {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "batch.blindPackage",
            "blind package or private answer key does not close with technical-pass candidates",
        ));
    }
    if let Some(package) = &expected_package {
        for review in batch
            .candidates
            .iter()
            .flat_map(|candidate| candidate.reviews.iter())
        {
            validate_submission_package_binding(&review.submission, package)?;
        }
    }
    Ok(())
}

fn validate_candidate(
    candidate: &SfxReviewCandidateRecordV1,
    policy_id: &str,
    policy_sha256: &str,
) -> Result<(), SfxCandidateReviewError> {
    validate_id("candidate.jobId", &candidate.job_id)?;
    for value in [
        &candidate.candidate_fingerprint_sha256,
        &candidate.prompt_plan_sha256,
        &candidate.capability_sha256,
    ] {
        validate_sha256("candidate.hash", value)?;
    }
    if let Some(error_code) = &candidate.terminal_error_code {
        validate_safe_text("candidate.terminalErrorCode", error_code, 128, false)?;
    }
    match candidate.state {
        SfxReviewCandidateState::Planned => {
            if candidate.terminal_error_code.is_some()
                || candidate.technical_assessment.is_some()
                || candidate.artifact_closure.is_some()
                || !candidate.reviews.is_empty()
                || candidate.current_review_sha256.is_some()
            {
                return Err(candidate_state_error());
            }
        }
        SfxReviewCandidateState::RuntimeFailed | SfxReviewCandidateState::RuntimeCancelled => {
            if candidate.terminal_error_code.is_none()
                || candidate.technical_assessment.is_some()
                || candidate.artifact_closure.is_some()
                || !candidate.reviews.is_empty()
                || candidate.current_review_sha256.is_some()
            {
                return Err(candidate_state_error());
            }
        }
        SfxReviewCandidateState::GeneratedPendingTechnical => {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "candidate.state",
                "generated_pending_technical is transient and must not be persisted as a pass",
            ));
        }
        SfxReviewCandidateState::TechnicalRejected => {
            if candidate
                .technical_assessment
                .as_ref()
                .is_none_or(|assessment| assessment.passed)
                || !candidate.reviews.is_empty()
                || candidate.terminal_error_code.is_some()
                || candidate.current_review_sha256.is_some()
            {
                return Err(candidate_state_error());
            }
        }
        SfxReviewCandidateState::AwaitingHumanReview => {
            if candidate
                .technical_assessment
                .as_ref()
                .is_none_or(|assessment| !assessment.passed)
                || candidate.artifact_closure.is_none()
                || !candidate.reviews.is_empty()
                || candidate.current_review_sha256.is_some()
                || candidate.terminal_error_code.is_some()
            {
                return Err(candidate_state_error());
            }
        }
        SfxReviewCandidateState::HumanReviewed => {
            if candidate
                .technical_assessment
                .as_ref()
                .is_none_or(|assessment| !assessment.passed)
                || candidate.artifact_closure.is_none()
                || candidate.reviews.is_empty()
                || candidate.terminal_error_code.is_some()
                || candidate.current_review_sha256.as_deref()
                    != candidate
                        .reviews
                        .last()
                        .map(|review| review.review_sha256.as_str())
            {
                return Err(candidate_state_error());
            }
        }
    }
    if let Some(assessment) = &candidate.technical_assessment {
        let policy =
            assessment.policy_id.as_str() == policy_id && assessment.policy_sha256 == policy_sha256;
        if !policy {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "candidate.technicalAssessment",
                "technical assessment policy identity does not match its extension",
            ));
        }
        validate_assessment_identity(assessment, &candidate.candidate_fingerprint_sha256)?;
        validate_check_applicability(assessment, candidate.loop_expected)?;
        if assessment.artifact_closure != candidate.artifact_closure {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "candidate.artifactClosure",
                "candidate artifact closure differs from the technical assessment",
            ));
        }
    }
    let mut review_ids = HashSet::new();
    let mut expected_revision = 1_u32;
    let mut parent = None;
    for review in &candidate.reviews {
        validate_human_submission(&review.submission)?;
        if review.submission.candidate_fingerprint_sha256 != candidate.candidate_fingerprint_sha256
            || review.submission.revision != expected_revision
            || review.submission.supersedes_review_sha256 != parent
            || !review_ids.insert(&review.submission.review_id)
            || hash(&review.submission, "submission")? != review.submission_sha256
            || review_revision_sha256(review)? != review.review_sha256
            || review.human_passed != human_passed(&review.submission)
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "candidate.reviews",
                "human review revision chain, identity, or canonical hash is invalid",
            ));
        }
        validate_timestamp(&review.created_at)?;
        parent = Some(review.review_sha256.clone());
        expected_revision = expected_revision.saturating_add(1);
    }
    Ok(())
}

fn validate_assessment(
    assessment: &SfxTechnicalQaAssessmentV1,
    candidate_fingerprint: &str,
    policy: &SfxTechnicalQaPolicyV1,
    policy_sha256: &str,
    loop_expected: bool,
) -> Result<(), SfxCandidateReviewError> {
    if assessment.policy_id != policy.policy_id || assessment.policy_sha256 != policy_sha256 {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "assessment.policy",
            "technical assessment does not match the injected policy",
        ));
    }
    validate_assessment_identity(assessment, candidate_fingerprint)?;
    validate_check_applicability(assessment, loop_expected)
}

fn validate_check_applicability(
    assessment: &SfxTechnicalQaAssessmentV1,
    loop_expected: bool,
) -> Result<(), SfxCandidateReviewError> {
    if assessment.metrics.is_some() {
        let always_applicable = &assessment.checks[..12];
        let tail = assessment.checks[12].status;
        let loop_boundary = assessment.checks[13].status;
        let loop_energy = assessment.checks[14].status;
        let branch_is_valid = if loop_expected {
            tail == SfxTechnicalCheckStatus::NotApplicable
                && loop_boundary != SfxTechnicalCheckStatus::NotApplicable
                && loop_energy != SfxTechnicalCheckStatus::NotApplicable
        } else {
            tail != SfxTechnicalCheckStatus::NotApplicable
                && loop_boundary == SfxTechnicalCheckStatus::NotApplicable
                && loop_energy == SfxTechnicalCheckStatus::NotApplicable
        };
        if always_applicable
            .iter()
            .any(|check| check.status == SfxTechnicalCheckStatus::NotApplicable)
            || !branch_is_valid
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "assessment.checks",
                "mandatory, tail, and loop checks do not match the authoritative applicability table",
            ));
        }
        if assessment.passed
            && assessment.checks.iter().any(|check| {
                check.status != SfxTechnicalCheckStatus::Passed
                    && check.status != SfxTechnicalCheckStatus::NotApplicable
            })
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "assessment.checks",
                "every applicable technical check must pass before technical approval",
            ));
        }
    }
    Ok(())
}

fn validate_assessment_against_job_result(
    assessment: &SfxTechnicalQaAssessmentV1,
    result: &JobResult,
) -> Result<(), SfxCandidateReviewError> {
    let Some(mastering) = &result.mastering else {
        if assessment.artifact_closure.is_none()
            && assessment
                .failure_codes
                .contains(&SfxTechnicalFailureCode::ArtifactMissing)
        {
            return Ok(());
        }
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "assessment.artifactClosure",
            "technical assessment does not reflect the missing mastering ledger",
        ));
    };
    let metrics_are_finite = |metrics: &crate::SfxMasteringMetrics| {
        [
            metrics.peak_dbfs,
            metrics.rms_dbfs,
            metrics.sub_bass_ratio,
            metrics.body_ratio,
            metrics.presence_ratio,
            metrics.harsh_band_ratio,
            metrics.harsh_center_hz,
            metrics.dominant_frequency_hz,
        ]
        .into_iter()
        .all(f64::is_finite)
    };
    if !result.elapsed_seconds.is_finite()
        || !result.generation_seconds.is_finite()
        || !metrics_are_finite(&mastering.raw_metrics)
        || !metrics_are_finite(&mastering.final_metrics)
    {
        if assessment.artifact_closure.is_none()
            && assessment
                .failure_codes
                .contains(&SfxTechnicalFailureCode::NonFiniteMetric)
        {
            return Ok(());
        }
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "assessment.artifactClosure",
            "technical assessment does not reflect non-finite authoritative metrics",
        ));
    }
    let Some(closure) = &assessment.artifact_closure else {
        return Ok(());
    };
    let file_name = |path: &std::path::Path| {
        path.file_name()
            .and_then(|value| value.to_str())
            .map(str::to_owned)
    };
    if closure.mastered.relative_path != file_name(&result.wav_path).unwrap_or_default()
        || closure.raw.relative_path != file_name(&mastering.raw_wav_path).unwrap_or_default()
        || closure.audit.relative_path != file_name(&mastering.audit_json_path).unwrap_or_default()
        || closure.mastered.sha256 != result.sha256
        || closure.mastered.sha256 != mastering.mastered_sha256
        || closure.raw.sha256 != mastering.raw_sha256
        || closure.audit.sha256 != mastering.audit_sha256
        || closure.mastered.bytes != result.bytes
        || closure.mastered.frames != result.frames
        || closure.mastered.sample_rate_hz != result.sample_rate_hz
        || closure.mastered.channels != result.channels
        || closure.mastered.sample_width_bits != result.sample_width_bits
        || closure.mastering_policy_version != mastering.policy_version
        || closure.mastering_profile != mastering.profile
        || closure.mastering_profile_fingerprint_sha256 != mastering.profile_fingerprint
        || closure.raw_metrics != fixed_mastering_metrics_for_closure(&mastering.raw_metrics)
        || closure.final_metrics != fixed_mastering_metrics_for_closure(&mastering.final_metrics)
        || closure.action_count != mastering.action_count
        || closure.passed != mastering.passed
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "assessment.artifactClosure",
            "technical assessment artifact closure does not match the authoritative job result",
        ));
    }
    Ok(())
}

fn fixed_mastering_metrics_for_closure(
    metrics: &crate::SfxMasteringMetrics,
) -> SfxMasteringMetricsFixedV1 {
    let db = |value: f64| {
        (value * 1_000.0)
            .round()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
    };
    let ratio = |value: f64| (value * 1_000_000.0).round().clamp(0.0, 1_000_000.0) as u32;
    let hz = |value: f64| (value * 1_000.0).round().clamp(0.0, u64::MAX as f64) as u64;
    SfxMasteringMetricsFixedV1 {
        peak_dbfs_milli: db(metrics.peak_dbfs),
        rms_dbfs_milli: db(metrics.rms_dbfs),
        sub_bass_ratio_ppm: ratio(metrics.sub_bass_ratio),
        body_ratio_ppm: ratio(metrics.body_ratio),
        presence_ratio_ppm: ratio(metrics.presence_ratio),
        harsh_band_ratio_ppm: ratio(metrics.harsh_band_ratio),
        harsh_center_hz_milli: hz(metrics.harsh_center_hz),
        dominant_frequency_hz_milli: hz(metrics.dominant_frequency_hz),
    }
}

fn validate_assessment_identity(
    assessment: &SfxTechnicalQaAssessmentV1,
    candidate_fingerprint: &str,
) -> Result<(), SfxCandidateReviewError> {
    if assessment.schema_version != SFX_REVIEW_SCHEMA_VERSION
        || assessment.candidate_fingerprint_sha256 != candidate_fingerprint
        || assessment
            .checks
            .iter()
            .map(|check| check.check_id.as_str())
            .ne(TECHNICAL_CHECK_IDS)
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "assessment",
            "technical assessment identity or check budget is invalid",
        ));
    }
    validate_id("assessment.policyId", &assessment.policy_id)?;
    validate_sha256("assessment.policySha256", &assessment.policy_sha256)?;
    validate_sha256(
        "assessment.candidateFingerprintSha256",
        &assessment.candidate_fingerprint_sha256,
    )?;
    validate_sha256("assessment.assessmentSha256", &assessment.assessment_sha256)?;
    let mut check_ids = HashSet::new();
    let mut failures = Vec::new();
    for check in &assessment.checks {
        validate_id("assessment.checks.checkId", &check.check_id)?;
        validate_safe_text("assessment.checks.detail", &check.detail, 320, true)?;
        if !check_ids.insert(&check.check_id) {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "assessment.checks",
                "technical check ids must be unique",
            ));
        }
        match (check.status, check.failure_code) {
            (SfxTechnicalCheckStatus::Failed, Some(code)) => failures.push(code),
            (SfxTechnicalCheckStatus::Failed, None)
            | (SfxTechnicalCheckStatus::Passed, Some(_))
            | (SfxTechnicalCheckStatus::NotApplicable, Some(_)) => {
                return Err(review_error(
                    SfxCandidateReviewErrorCode::ContractInvalid,
                    "assessment.checks",
                    "only a failed technical check may carry one failure code",
                ));
            }
            _ => {}
        }
    }
    let mut declared_failures = HashSet::new();
    let mut observed_failures = HashSet::new();
    if assessment
        .failure_codes
        .iter()
        .any(|code| !declared_failures.insert(*code))
        || failures.iter().any(|code| !observed_failures.insert(*code))
        || declared_failures != observed_failures
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "assessment.failureCodes",
            "failure codes must be the unique set projection of failed checks",
        ));
    }
    if assessment.passed
        != (observed_failures.is_empty()
            && assessment.metrics.is_some()
            && assessment.artifact_closure.is_some())
        || (!assessment.passed && observed_failures.is_empty())
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "assessment.passed",
            "technical pass must be derived from checks, metrics, and a verified closure",
        ));
    }
    if let Some(metrics) = &assessment.metrics {
        if metrics.clipped_sample_ratio_ppm > 1_000_000 {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "assessment.metrics",
                "technical fixed-point metrics are outside their bounded domain",
            ));
        }
        validate_sha256(
            "assessment.metrics.perceptualFingerprintSha256",
            &metrics.perceptual_fingerprint_sha256,
        )?;
    }
    if let Some(closure) = &assessment.artifact_closure {
        validate_artifact_closure(closure)?;
    }
    let mut unsigned = assessment.clone();
    unsigned.assessment_sha256.clear();
    if hash(&unsigned, "assessment")? != assessment.assessment_sha256 {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "assessment.assessmentSha256",
            "technical assessment canonical hash mismatch",
        ));
    }
    Ok(())
}

fn validate_artifact_closure(
    closure: &SfxReviewArtifactClosureV1,
) -> Result<(), SfxCandidateReviewError> {
    validate_artifact_ref(&closure.raw)?;
    validate_artifact_ref(&closure.audit)?;
    validate_relative_path(&closure.mastered.relative_path, true)?;
    validate_sha256("artifact.mastered.sha256", &closure.mastered.sha256)?;
    if closure.raw.relative_path == closure.mastered.relative_path
        || closure.raw.sha256 == closure.mastered.sha256
        || closure.mastered.bytes < 45
        || closure.mastered.frames == 0
        || closure.mastered.sample_rate_hz != 48_000
        || ![1, 2].contains(&closure.mastered.channels)
        || closure.mastered.sample_width_bits != 24
        || closure.mastering_policy_version != "timbre-sfx-mastering-v1"
        || closure.action_count == 0
        || !closure.passed
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "artifactClosure",
            "artifact closure paths, identities, audio contract, or mastering facts are invalid",
        ));
    }
    validate_sha256(
        "artifactClosure.masteringProfileFingerprintSha256",
        &closure.mastering_profile_fingerprint_sha256,
    )?;
    for metrics in [&closure.raw_metrics, &closure.final_metrics] {
        if [
            metrics.sub_bass_ratio_ppm,
            metrics.body_ratio_ppm,
            metrics.presence_ratio_ppm,
            metrics.harsh_band_ratio_ppm,
        ]
        .into_iter()
        .any(|value| value > 1_000_000)
        {
            return Err(review_error(
                SfxCandidateReviewErrorCode::ContractInvalid,
                "artifactClosure.metrics",
                "mastering fixed-point ratios are outside their bounded domain",
            ));
        }
    }
    Ok(())
}

fn validate_artifact_ref(
    artifact: &SfxManagedArtifactRefV1,
) -> Result<(), SfxCandidateReviewError> {
    validate_relative_path(&artifact.relative_path, false)?;
    validate_sha256("artifact.sha256", &artifact.sha256)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BlindPackageIdentity<'a> {
    schema_version: &'a str,
    policy_id: &'a str,
    policy_sha256: &'a str,
    request_id: &'a str,
    request_fingerprint_sha256: &'a str,
    slots: Vec<BlindSlotIdentity<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BlindSlotIdentity<'a> {
    slot_id: &'a str,
    loop_expected: bool,
    candidate_fingerprint_sha256: &'a str,
    technical_assessment_sha256: &'a str,
    variant_a_sha256: &'a str,
    variant_b_sha256: &'a str,
}

fn build_blind_package(
    request_id: &str,
    request_fingerprint_sha256: &str,
    policy_id: &str,
    policy_sha256: &str,
    candidates: &[SfxReviewCandidateRecordV1],
) -> Result<Option<SfxPrivateBlindPackageV1>, SfxCandidateReviewError> {
    let mut eligible = candidates
        .iter()
        .filter(|candidate| {
            candidate
                .technical_assessment
                .as_ref()
                .is_some_and(|assessment| assessment.passed)
                && candidate.artifact_closure.is_some()
        })
        .collect::<Vec<_>>();
    if eligible.is_empty() {
        return Ok(None);
    }
    eligible.sort_by_key(|candidate| {
        hash(
            &(
                policy_sha256,
                request_fingerprint_sha256,
                candidate.candidate_fingerprint_sha256.as_str(),
            ),
            "blindSlotOrder",
        )
        .unwrap_or_default()
    });
    let mut raw_slots = Vec::with_capacity(eligible.len());
    let mut answers = Vec::with_capacity(eligible.len());
    for candidate in eligible {
        let assessment = candidate
            .technical_assessment
            .as_ref()
            .expect("eligible candidate has assessment");
        let closure = candidate
            .artifact_closure
            .as_ref()
            .expect("eligible candidate has closure");
        let slot_hash = hash(
            &(
                policy_sha256,
                request_fingerprint_sha256,
                candidate.candidate_fingerprint_sha256.as_str(),
                assessment.assessment_sha256.as_str(),
            ),
            "blindSlot",
        )?;
        let slot_id = format!("slot-{}", &slot_hash[..20]);
        let raw_first = slot_hash.as_bytes()[20] % 2 == 0;
        let (a_kind, a, b_kind, b) = if raw_first {
            (
                SfxBlindVariantKind::Raw,
                closure.raw.clone(),
                SfxBlindVariantKind::Mastered,
                SfxManagedArtifactRefV1 {
                    relative_path: closure.mastered.relative_path.clone(),
                    sha256: closure.mastered.sha256.clone(),
                },
            )
        } else {
            (
                SfxBlindVariantKind::Mastered,
                SfxManagedArtifactRefV1 {
                    relative_path: closure.mastered.relative_path.clone(),
                    sha256: closure.mastered.sha256.clone(),
                },
                SfxBlindVariantKind::Raw,
                closure.raw.clone(),
            )
        };
        raw_slots.push((
            slot_id.clone(),
            candidate.loop_expected,
            candidate.candidate_fingerprint_sha256.clone(),
            assessment.assessment_sha256.clone(),
            a.sha256.clone(),
            b.sha256.clone(),
        ));
        answers.push(SfxBlindAnswerKeyEntryV1 {
            slot_id,
            candidate_fingerprint_sha256: candidate.candidate_fingerprint_sha256.clone(),
            variant_a_kind: a_kind,
            variant_b_kind: b_kind,
            variant_a_artifact: a,
            variant_b_artifact: b,
        });
    }
    let identity = BlindPackageIdentity {
        schema_version: SFX_REVIEW_SCHEMA_VERSION,
        policy_id,
        policy_sha256,
        request_id,
        request_fingerprint_sha256,
        slots: raw_slots
            .iter()
            .map(
                |(slot, loop_expected, candidate, assessment, a, b)| BlindSlotIdentity {
                    slot_id: slot,
                    loop_expected: *loop_expected,
                    candidate_fingerprint_sha256: candidate,
                    technical_assessment_sha256: assessment,
                    variant_a_sha256: a,
                    variant_b_sha256: b,
                },
            )
            .collect(),
    };
    let package_sha256 = hash(&identity, "blindPackage")?;
    let package_id = format!("sfx-review-package-{}", &package_sha256[..24]);
    let slots = raw_slots
        .into_iter()
        .map(|(slot_id, loop_expected, candidate, assessment, a, b)| {
            Ok(SfxBlindReviewSlotV1 {
                variant_a: SfxBlindVariantV1 {
                    label: "A".to_owned(),
                    artifact_token: artifact_token(&package_sha256, &slot_id, "a", &a)?,
                    artifact_sha256: a,
                },
                variant_b: SfxBlindVariantV1 {
                    label: "B".to_owned(),
                    artifact_token: artifact_token(&package_sha256, &slot_id, "b", &b)?,
                    artifact_sha256: b,
                },
                slot_id,
                loop_expected,
                candidate_fingerprint_sha256: candidate,
                technical_assessment_sha256: assessment,
            })
        })
        .collect::<Result<Vec<_>, SfxCandidateReviewError>>()?;
    Ok(Some(SfxPrivateBlindPackageV1 {
        public: SfxBlindReviewPackageV1 {
            schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
            package_id,
            package_sha256,
            policy_id: policy_id.to_owned(),
            policy_sha256: policy_sha256.to_owned(),
            request_id: request_id.to_owned(),
            request_fingerprint_sha256: request_fingerprint_sha256.to_owned(),
            slots,
            human_review_required: true,
            qualification_granted: false,
        },
        answer_key: answers,
    }))
}

fn artifact_token(
    package_sha256: &str,
    slot_id: &str,
    variant: &str,
    artifact_sha256: &str,
) -> Result<String, SfxCandidateReviewError> {
    let token_hash = hash(
        &(package_sha256, slot_id, variant, artifact_sha256),
        "artifactToken",
    )?;
    Ok(format!("sfx-review-artifact-{token_hash}"))
}

fn recompute_summary(
    batch: &SfxReviewBatchRecordV1,
) -> Result<SfxReviewBatchSummaryV1, SfxCandidateReviewError> {
    let mut summary = empty_summary(batch.expected_candidate_count);
    summary.observed_candidate_count = u8::try_from(batch.candidates.len()).map_err(|_| {
        review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "summary",
            "candidate count exceeds the bounded summary representation",
        )
    })?;
    let mut has_pending = false;
    for candidate in &batch.candidates {
        match candidate.state {
            SfxReviewCandidateState::Planned
            | SfxReviewCandidateState::GeneratedPendingTechnical => has_pending = true,
            SfxReviewCandidateState::RuntimeFailed => summary.runtime_failure_count += 1,
            SfxReviewCandidateState::RuntimeCancelled => summary.runtime_cancelled_count += 1,
            SfxReviewCandidateState::TechnicalRejected
            | SfxReviewCandidateState::AwaitingHumanReview
            | SfxReviewCandidateState::HumanReviewed => summary.generated_count += 1,
        }
        if let Some(assessment) = &candidate.technical_assessment {
            if assessment.passed {
                summary.technical_pass_count += 1;
            } else {
                summary.technical_rejection_count += 1;
            }
            if assessment
                .failure_codes
                .contains(&SfxTechnicalFailureCode::DuplicateAudio)
            {
                summary.duplicate_count += 1;
            }
        }
        if candidate.state == SfxReviewCandidateState::AwaitingHumanReview {
            summary.awaiting_human_review_count += 1;
        }
        if let Some(review) = candidate.reviews.last() {
            summary.human_reviewed_count += 1;
            if review.human_passed {
                summary.human_pass_count += 1;
            } else {
                summary.human_fail_count += 1;
                if candidate
                    .technical_assessment
                    .as_ref()
                    .is_some_and(|assessment| assessment.passed)
                {
                    summary.machine_false_reassurance_count += 1;
                }
            }
            if !review.submission.pleasant_and_safe
                || review
                    .submission
                    .rejection_codes
                    .contains(&SfxHumanRejectionCode::PiercingOrHarsh)
            {
                summary.severe_failure_count += 1;
            }
        }
    }
    summary.status =
        if has_pending || summary.observed_candidate_count != summary.expected_candidate_count {
            SfxReviewBatchStatus::Incomplete
        } else if summary.awaiting_human_review_count > 0 {
            SfxReviewBatchStatus::AwaitingHumanReview
        } else if summary.runtime_failure_count > 0
            || summary.runtime_cancelled_count > 0
            || summary.technical_rejection_count > 0
            || summary.human_fail_count > 0
        {
            SfxReviewBatchStatus::ReviewCompleteWithFailures
        } else {
            SfxReviewBatchStatus::ReviewComplete
        };
    summary.summary_sha256.clear();
    summary.summary_sha256 = hash(&summary, "summary")?;
    Ok(summary)
}

fn empty_summary(expected: u8) -> SfxReviewBatchSummaryV1 {
    SfxReviewBatchSummaryV1 {
        expected_candidate_count: expected,
        observed_candidate_count: 0,
        runtime_failure_count: 0,
        runtime_cancelled_count: 0,
        generated_count: 0,
        technical_pass_count: 0,
        technical_rejection_count: 0,
        human_reviewed_count: 0,
        human_pass_count: 0,
        human_fail_count: 0,
        severe_failure_count: 0,
        machine_false_reassurance_count: 0,
        duplicate_count: 0,
        awaiting_human_review_count: 0,
        status: SfxReviewBatchStatus::Incomplete,
        qualification_granted: false,
        summary_sha256: String::new(),
    }
}

fn project_batch(
    batch: &SfxReviewBatchRecordV1,
) -> Result<SfxReviewBatchProjectionV1, SfxCandidateReviewError> {
    let package = batch
        .blind_package
        .as_ref()
        .map(|package| package.public.clone());
    let candidates = batch
        .candidates
        .iter()
        .map(|candidate| {
            let blind_slot_id = package.as_ref().and_then(|package| {
                package
                    .slots
                    .iter()
                    .find(|slot| {
                        slot.candidate_fingerprint_sha256 == candidate.candidate_fingerprint_sha256
                    })
                    .map(|slot| slot.slot_id.clone())
            });
            let current_review = candidate.reviews.last();
            let disposition = match (candidate.state, current_review) {
                (SfxReviewCandidateState::Planned, _) => "pending_generation",
                (SfxReviewCandidateState::RuntimeFailed, _) => "runtime_failed",
                (SfxReviewCandidateState::RuntimeCancelled, _) => "runtime_cancelled",
                (SfxReviewCandidateState::GeneratedPendingTechnical, _) => {
                    "pending_technical_review"
                }
                (SfxReviewCandidateState::TechnicalRejected, _) => "technical_rejected",
                (SfxReviewCandidateState::AwaitingHumanReview, _) => "awaiting_human_review",
                (SfxReviewCandidateState::HumanReviewed, Some(review)) if review.human_passed => {
                    "source_development_review_passed"
                }
                (SfxReviewCandidateState::HumanReviewed, Some(_)) => "human_rejected",
                (SfxReviewCandidateState::HumanReviewed, None) => "review_record_invalid",
            };
            SfxReviewCandidateProjectionV1 {
                blind_slot_id,
                state: candidate.state,
                terminal_error_code: candidate.terminal_error_code.clone(),
                technical_failure_codes: candidate
                    .technical_assessment
                    .as_ref()
                    .map_or_else(Vec::new, |assessment| assessment.failure_codes.clone()),
                technical_assessment_sha256: candidate
                    .technical_assessment
                    .as_ref()
                    .map(|assessment| assessment.assessment_sha256.clone()),
                human_review_sha256: candidate.current_review_sha256.clone(),
                human_review_revision_count: u32::try_from(candidate.reviews.len())
                    .unwrap_or(u32::MAX),
                source_development_disposition: disposition.to_owned(),
                qualification_granted: false,
            }
        })
        .collect();
    Ok(SfxReviewBatchProjectionV1 {
        schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
        request_id: batch.request_id.clone(),
        category: batch.category,
        summary: batch.summary.clone(),
        candidates,
        package,
        qualification_granted: false,
    })
}

fn validate_human_submission(
    submission: &SfxHumanReviewSubmissionV1,
) -> Result<(), SfxCandidateReviewError> {
    if submission.schema_version != SFX_REVIEW_SCHEMA_VERSION {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "schemaVersion",
            "unsupported human review schema version",
        ));
    }
    if submission.reviewer_kind != "human" {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewerInvalid,
            "reviewerKind",
            "SFX review may only be submitted by an explicit human reviewer",
        ));
    }
    for (field, value) in [
        ("reviewId", submission.review_id.as_str()),
        ("reviewerId", submission.reviewer_id.as_str()),
        ("packageId", submission.package_id.as_str()),
        ("slotId", submission.slot_id.as_str()),
    ] {
        validate_id(field, value)?;
    }
    for (field, value) in [
        ("packageSha256", submission.package_sha256.as_str()),
        (
            "candidateFingerprintSha256",
            submission.candidate_fingerprint_sha256.as_str(),
        ),
        ("variantASha256", submission.variant_a_sha256.as_str()),
        ("variantBSha256", submission.variant_b_sha256.as_str()),
    ] {
        validate_sha256(field, value)?;
    }
    if let Some(parent) = &submission.supersedes_review_sha256 {
        validate_sha256("supersedesReviewSha256", parent)?;
    }
    validate_safe_text("notes", &submission.notes, 1_000, true)?;
    if submission.revision == 0 || submission.revision > 1_000 {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "revision",
            "review revision must be between 1 and 1000",
        ));
    }
    let mut codes = HashSet::new();
    if submission.rejection_codes.len() > 11
        || submission
            .rejection_codes
            .iter()
            .any(|code| !codes.insert(*code))
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "rejectionCodes",
            "rejection codes must be unique and bounded",
        ));
    }
    let passed = human_passed(submission);
    if passed != submission.rejection_codes.is_empty() {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "rejectionCodes",
            "every failed core judgment requires a rejection code and a full pass forbids one",
        ));
    }
    if !passed && submission.commercial_readiness != SfxCommercialReadiness::NotReady {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "commercialReadiness",
            "a failed human review cannot claim source or commercial readiness",
        ));
    }
    if submission
        .rejection_codes
        .contains(&SfxHumanRejectionCode::OtherDescribed)
        && (submission.notes != submission.notes.trim()
            || submission.notes.trim().chars().count() < 8)
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ReviewInvalid,
            "notes",
            "other_described requires a meaningful human explanation",
        ));
    }
    Ok(())
}

fn human_passed(submission: &SfxHumanReviewSubmissionV1) -> bool {
    submission.recognizable_event
        && submission.matches_design_spec
        && submission.pleasant_and_safe
        && submission.usable_as_layer
        && submission.usable_as_finished_effect
        && submission.preferred_variant != SfxPreferredVariant::BothUnusable
}

fn validate_submission_package_binding(
    submission: &SfxHumanReviewSubmissionV1,
    package: &SfxPrivateBlindPackageV1,
) -> Result<(), SfxCandidateReviewError> {
    if package.public.package_id != submission.package_id
        || package.public.package_sha256 != submission.package_sha256
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::StalePackage,
            "package",
            "human submission does not bind the current package identity",
        ));
    }
    let slot = package
        .public
        .slots
        .iter()
        .find(|slot| slot.slot_id == submission.slot_id)
        .ok_or_else(|| {
            review_error(
                SfxCandidateReviewErrorCode::Tamper,
                "slotId",
                "blind slot is not part of the supplied package",
            )
        })?;
    if slot.candidate_fingerprint_sha256 != submission.candidate_fingerprint_sha256
        || slot.variant_a.artifact_sha256 != submission.variant_a_sha256
        || slot.variant_b.artifact_sha256 != submission.variant_b_sha256
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Tamper,
            "slot",
            "candidate or A/B artifact hashes were substituted",
        ));
    }
    Ok(())
}

fn require_review_revision_parent(
    candidate: &SfxReviewCandidateRecordV1,
    submission: &SfxHumanReviewSubmissionV1,
) -> Result<(), SfxCandidateReviewError> {
    let expected_revision = u32::try_from(candidate.reviews.len())
        .unwrap_or(u32::MAX)
        .saturating_add(1);
    let expected_parent = candidate.current_review_sha256.as_deref();
    if submission.revision != expected_revision
        || submission.supersedes_review_sha256.as_deref() != expected_parent
        || (expected_revision == 1 && submission.supersedes_review_sha256.is_some())
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Conflict,
            "revision",
            "review revision or supersedes hash is stale",
        ));
    }
    Ok(())
}

fn review_revision_sha256(
    revision: &SfxHumanReviewRevisionV1,
) -> Result<String, SfxCandidateReviewError> {
    let mut unsigned = revision.clone();
    unsigned.review_sha256.clear();
    hash(&unsigned, "reviewRevision")
}

fn append_event(
    extension: &mut SfxCandidateReviewExtensionV1,
    kind: SfxReviewEventKind,
    request_id: &str,
    candidate_fingerprint_sha256: Option<&str>,
    review_sha256: Option<&str>,
    created_at: &str,
) -> Result<(), SfxCandidateReviewError> {
    if extension.events.len() >= MAX_REVIEW_EVENTS {
        return Err(review_error(
            SfxCandidateReviewErrorCode::Storage,
            "events",
            "bounded review event log is full",
        ));
    }
    let mut event = SfxReviewEventV1 {
        event_id: String::new(),
        sequence: u32::try_from(extension.events.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1),
        kind,
        request_id: request_id.to_owned(),
        candidate_fingerprint_sha256: candidate_fingerprint_sha256.map(str::to_owned),
        review_sha256: review_sha256.map(str::to_owned),
        created_at: created_at.to_owned(),
        previous_event_sha256: extension.event_head_sha256.clone(),
        event_sha256: String::new(),
    };
    event.event_id = review_event_id(&event)?;
    event.event_sha256 = review_event_sha256(&event)?;
    extension.event_head_sha256 = Some(event.event_sha256.clone());
    extension.events.push(event);
    extension.event_count = u32::try_from(extension.events.len()).map_err(|_| {
        review_error(
            SfxCandidateReviewErrorCode::Storage,
            "events",
            "event count exceeds its durable integer budget",
        )
    })?;
    Ok(())
}

fn review_event_id(event: &SfxReviewEventV1) -> Result<String, SfxCandidateReviewError> {
    let identity = hash(
        &(
            event.sequence,
            &event.kind,
            &event.request_id,
            &event.candidate_fingerprint_sha256,
            &event.review_sha256,
            &event.created_at,
            &event.previous_event_sha256,
        ),
        "reviewEventIdentity",
    )?;
    Ok(format!("sfx-review-event-{}", &identity[..24]))
}

fn review_event_sha256(event: &SfxReviewEventV1) -> Result<String, SfxCandidateReviewError> {
    let mut unsigned = event.clone();
    unsigned.event_sha256.clear();
    hash(&unsigned, "reviewEvent")
}

fn event_reference_error(expected: &'static str) -> SfxCandidateReviewError {
    review_error(
        SfxCandidateReviewErrorCode::Tamper,
        "extension.events",
        format!("event log is missing or contradicts its {expected}"),
    )
}

fn candidate_state_error() -> SfxCandidateReviewError {
    review_error(
        SfxCandidateReviewErrorCode::ContractInvalid,
        "candidate.state",
        "candidate state contradicts its terminal, technical, artifact, or human facts",
    )
}

fn validate_id(field: &'static str, value: &str) -> Result<(), SfxCandidateReviewError> {
    let mut characters = value.chars();
    let first = characters
        .next()
        .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit());
    if value.is_empty()
        || value.len() > 128
        || !first
        || !characters.all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '.' | '_' | '-')
        })
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            field,
            "must be a lowercase safe identifier up to 128 bytes",
        ));
    }
    Ok(())
}

fn validate_sha256(field: &'static str, value: &str) -> Result<(), SfxCandidateReviewError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            field,
            "must be a lowercase SHA-256",
        ));
    }
    Ok(())
}

fn validate_token(field: &'static str, value: &str) -> Result<(), SfxCandidateReviewError> {
    let Some(hash) = value.strip_prefix("sfx-review-artifact-") else {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ArtifactInvalid,
            field,
            "artifact token prefix is invalid",
        ));
    };
    validate_sha256(field, hash)
}

fn validate_relative_path(value: &str, wav: bool) -> Result<(), SfxCandidateReviewError> {
    let valid = !value.is_empty()
        && value.len() <= 240
        && !value.starts_with('/')
        && !value.starts_with("\\\\")
        && !value.contains('\\')
        && !value.contains(':')
        && !value
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/'))
        && (!wav || value.ends_with(".wav"));
    if !valid {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ArtifactInvalid,
            "relativePath",
            "artifact path must be a bounded managed relative path",
        ));
    }
    Ok(())
}

fn validate_safe_text(
    field: &'static str,
    value: &str,
    maximum: usize,
    allow_empty: bool,
) -> Result<(), SfxCandidateReviewError> {
    if (!allow_empty && value.trim().is_empty())
        || value.chars().count() > maximum
        || value.chars().any(char::is_control)
    {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            field,
            "must be bounded non-control text",
        ));
    }
    Ok(())
}

fn validate_timestamp(value: &str) -> Result<(), SfxCandidateReviewError> {
    if value.len() < 20 || !value.ends_with('Z') || !value.contains('T') {
        return Err(review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            "createdAt",
            "trusted clock must return an RFC 3339 UTC timestamp",
        ));
    }
    Ok(())
}

fn hash<T: Serialize>(value: &T, field: &'static str) -> Result<String, SfxCandidateReviewError> {
    canonical_sha256(value).map_err(|error| {
        review_error(
            SfxCandidateReviewErrorCode::ContractInvalid,
            field,
            format!("canonical fingerprint failed: {error}"),
        )
    })
}

fn storage_error(error: impl Display) -> SfxCandidateReviewError {
    review_error(
        SfxCandidateReviewErrorCode::Storage,
        "projectDocument",
        error.to_string(),
    )
}

fn review_error(
    code: SfxCandidateReviewErrorCode,
    field: &'static str,
    message: impl Into<String>,
) -> SfxCandidateReviewError {
    SfxCandidateReviewError {
        code,
        field,
        message: message.into(),
    }
}

fn current_timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!(
        "{}.{:03}Z",
        seconds_to_rfc3339(duration.as_secs()),
        duration.subsec_millis()
    )
}

fn seconds_to_rfc3339(seconds: u64) -> String {
    let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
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
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}")
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Arc, Barrier, Mutex};

    use timbre_domain::{ProjectId, ProjectRevision};

    use super::*;

    #[derive(Debug)]
    struct ReviewMemoryStore {
        document: Mutex<ProjectDocument>,
    }

    impl ProjectDocumentStorePort for ReviewMemoryStore {
        fn load(&self) -> Result<ValidatedProjectDocument, crate::ProjectDocumentStoreError> {
            ValidatedProjectDocument::new(self.document.lock().expect("document").clone())
        }

        fn compare_and_swap(
            &self,
            expected_revision: ProjectRevision,
            document: &ValidatedProjectDocument,
        ) -> Result<ProjectDocumentStoreCasOutcome, crate::ProjectDocumentStoreError> {
            let mut current = self.document.lock().expect("document");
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

    struct NoopEngine;

    impl crate::GenerationEnginePort for NoopEngine {
        fn run(
            &self,
            _request: crate::GenerationEngineRequest,
            _progress: &mut dyn FnMut(crate::EngineProgress),
            _cancel_token: &crate::GenerationCancelToken,
        ) -> Result<crate::GenerationEngineResult, crate::GenerationEngineError> {
            Err(crate::GenerationEngineError::new(
                crate::GenerationEngineErrorKind::Worker,
                "unused review test engine",
            ))
        }
    }

    struct UnusedQa;

    impl SfxTechnicalQaPort for UnusedQa {
        fn assess(
            &self,
            _input: &SfxTechnicalQaInputV1,
        ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure> {
            Err(SfxTechnicalQaFailure::new("UNUSED_QA", "not called"))
        }
    }

    struct InjectedQa {
        assessment: SfxTechnicalQaAssessmentV1,
    }

    impl SfxTechnicalQaPort for InjectedQa {
        fn assess(
            &self,
            _input: &SfxTechnicalQaInputV1,
        ) -> Result<SfxTechnicalQaAssessmentV1, SfxTechnicalQaFailure> {
            Ok(self.assessment.clone())
        }
    }

    struct UnusedReader;

    impl SfxReviewArtifactReaderPort for UnusedReader {
        fn read_verified(
            &self,
            _artifact: &SfxManagedArtifactRefV1,
            _maximum_bytes: u64,
        ) -> Result<Vec<u8>, SfxReviewArtifactReadFailure> {
            Err(SfxReviewArtifactReadFailure {
                code: "UNUSED_READER".to_owned(),
                message: "not called".to_owned(),
            })
        }
    }

    struct FixedClock;

    impl SfxReviewClock for FixedClock {
        fn now_rfc3339(&self) -> String {
            "2026-08-15T00:00:03Z".to_owned()
        }
    }

    fn sha(digit: char) -> String {
        std::iter::repeat_n(digit, 64).collect()
    }

    fn fixed_metrics() -> SfxMasteringMetricsFixedV1 {
        SfxMasteringMetricsFixedV1 {
            peak_dbfs_milli: -6_000,
            rms_dbfs_milli: -18_000,
            sub_bass_ratio_ppm: 100_000,
            body_ratio_ppm: 300_000,
            presence_ratio_ppm: 250_000,
            harsh_band_ratio_ppm: 50_000,
            harsh_center_hz_milli: 3_000_000,
            dominant_frequency_hz_milli: 440_000,
        }
    }

    fn closure(index: u8) -> SfxReviewArtifactClosureV1 {
        SfxReviewArtifactClosureV1 {
            raw: SfxManagedArtifactRefV1 {
                relative_path: format!("candidate-{index}.raw.wav"),
                sha256: sha(char::from(b'a' + index)),
            },
            mastered: SfxMasteredArtifactRefV1 {
                relative_path: format!("candidate-{index}.wav"),
                sha256: sha(char::from(b'1' + index)),
                bytes: 144_044,
                frames: 48_000,
                sample_rate_hz: 48_000,
                channels: 1,
                sample_width_bits: 24,
            },
            audit: SfxManagedArtifactRefV1 {
                relative_path: format!("candidate-{index}.mastering.json"),
                sha256: sha(char::from(b'd' + index)),
            },
            mastering_policy_version: "timbre-sfx-mastering-v1".to_owned(),
            mastering_profile: SfxMasteringProfile::GeneralTransparent,
            mastering_profile_fingerprint_sha256: sha('e'),
            raw_metrics: fixed_metrics(),
            final_metrics: fixed_metrics(),
            action_count: 1,
            passed: true,
        }
    }

    fn assessment(
        index: u8,
        failure: Option<SfxTechnicalFailureCode>,
    ) -> SfxTechnicalQaAssessmentV1 {
        let artifact_closure = closure(index);
        let checks = TECHNICAL_CHECK_IDS
            .into_iter()
            .map(|id| {
                let selected = failure.is_some() && id == "duplicate";
                SfxTechnicalCheckV1 {
                    check_id: id.to_owned(),
                    status: if selected {
                        SfxTechnicalCheckStatus::Failed
                    } else if id == "loop_boundary" || id == "loop_energy" {
                        SfxTechnicalCheckStatus::NotApplicable
                    } else {
                        SfxTechnicalCheckStatus::Passed
                    },
                    failure_code: if selected { failure } else { None },
                    detail: "fixture check".to_owned(),
                }
            })
            .collect();
        finalize_sfx_technical_assessment(SfxTechnicalQaAssessmentV1 {
            schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
            policy_id: "timbre-sfx-technical-qa-v1".to_owned(),
            policy_sha256: sha('9'),
            candidate_fingerprint_sha256: sha(char::from(b'6' + index)),
            checks,
            failure_codes: failure.into_iter().collect(),
            passed: failure.is_none(),
            metrics: Some(SfxTechnicalQaMetricsV1 {
                duration_ms: 1_000,
                peak_dbfs_milli: -6_000,
                rms_dbfs_milli: -18_000,
                clipped_sample_ratio_ppm: 0,
                tail_rms_dbfs_milli: -60_000,
                loop_boundary_rms_dbfs_milli: None,
                loop_energy_drift_db_milli: None,
                perceptual_fingerprint_sha256: sha('8'),
            }),
            artifact_closure: Some(artifact_closure),
            assessment_sha256: String::new(),
        })
        .expect("fixture assessment")
    }

    fn runtime_candidate(index: u8, cancelled: bool) -> SfxReviewCandidateRecordV1 {
        SfxReviewCandidateRecordV1 {
            candidate_index: index + 1,
            loop_expected: false,
            candidate_fingerprint_sha256: sha(char::from(b'6' + index)),
            prompt_plan_sha256: sha('2'),
            capability_sha256: sha('3'),
            job_id: format!("job-{index}"),
            state: if cancelled {
                SfxReviewCandidateState::RuntimeCancelled
            } else {
                SfxReviewCandidateState::RuntimeFailed
            },
            terminal_error_code: Some(
                if cancelled {
                    "cancelled"
                } else {
                    "worker_failed"
                }
                .to_owned(),
            ),
            technical_assessment: None,
            artifact_closure: None,
            reviews: Vec::new(),
            current_review_sha256: None,
        }
    }

    fn submission() -> SfxHumanReviewSubmissionV1 {
        SfxHumanReviewSubmissionV1 {
            schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
            review_id: "human-review-01".to_owned(),
            revision: 1,
            reviewer_kind: "human".to_owned(),
            reviewer_id: "reviewer-01".to_owned(),
            package_id: "sfx-review-package-111111111111111111111111".to_owned(),
            package_sha256: sha('1'),
            slot_id: "slot-11111111111111111111".to_owned(),
            candidate_fingerprint_sha256: sha('6'),
            variant_a_sha256: sha('4'),
            variant_b_sha256: sha('5'),
            recognizable_event: true,
            matches_design_spec: true,
            pleasant_and_safe: true,
            usable_as_layer: true,
            usable_as_finished_effect: true,
            commercial_readiness: SfxCommercialReadiness::CommercialCandidate,
            preferred_variant: SfxPreferredVariant::A,
            rejection_codes: Vec::new(),
            notes: "human fixture".to_owned(),
            supersedes_review_sha256: None,
        }
    }

    #[test]
    fn fixed_point_assessment_hash_is_canonical_and_sensitive_to_metrics() {
        let original = assessment(0, None);
        validate_assessment_identity(&original, &sha('6')).expect("valid assessment");
        let mut changed = original.clone();
        changed.metrics.as_mut().expect("metrics").rms_dbfs_milli -= 1;
        let changed = finalize_sfx_technical_assessment(changed).expect("changed assessment");
        assert_ne!(changed.assessment_sha256, original.assessment_sha256);

        let mut hidden_failure = original;
        hidden_failure.checks[0].status = SfxTechnicalCheckStatus::Failed;
        hidden_failure.checks[0].failure_code = Some(SfxTechnicalFailureCode::FormatInvalid);
        let hidden_failure =
            finalize_sfx_technical_assessment(hidden_failure).expect("forged hash");
        assert!(validate_assessment_identity(&hidden_failure, &sha('6')).is_err());
    }

    #[test]
    fn authoritative_loop_intent_controls_tail_and_loop_check_applicability() {
        let policy: SfxTechnicalQaPolicyV1 = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../schemas/sfx/profiles/sfx-technical-qa-policy.v1.json"
        )))
        .expect("policy");
        let policy_sha256 = policy.sha256().expect("policy hash");
        let mut one_shot = assessment(0, None);
        one_shot.policy_sha256 = policy_sha256.clone();
        one_shot.checks[13].status = SfxTechnicalCheckStatus::NotApplicable;
        one_shot.checks[14].status = SfxTechnicalCheckStatus::NotApplicable;
        let one_shot = finalize_sfx_technical_assessment(one_shot).expect("one-shot assessment");
        validate_assessment(&one_shot, &sha('6'), &policy, &policy_sha256, false)
            .expect("one-shot applicability");
        assert!(validate_assessment(&one_shot, &sha('6'), &policy, &policy_sha256, true).is_err());

        let mut skipped_mandatory = one_shot.clone();
        skipped_mandatory.checks[1].status = SfxTechnicalCheckStatus::NotApplicable;
        let skipped_mandatory = finalize_sfx_technical_assessment(skipped_mandatory)
            .expect("skipped mandatory assessment");
        let injected = InjectedQa {
            assessment: skipped_mandatory,
        };
        let injected_assessment = injected
            .assess(&SfxTechnicalQaInputV1 {
                candidate_fingerprint_sha256: sha('6'),
                target_duration_ms: 1_000,
                loop_expected: false,
                job_id: "fake-qa-job".to_owned(),
                result: JobResult {
                    wav_path: std::path::PathBuf::from("unused.wav"),
                    delivered_artifact: None,
                    sample_rate_hz: 48_000,
                    channels: 1,
                    sample_width_bits: 24,
                    frames: 48_000,
                    bytes: 144_044,
                    sha256: sha('1'),
                    engine: "fake".to_owned(),
                    elapsed_seconds: 1.0,
                    generation_seconds: 1.0,
                    gpu_peak_allocated_bytes: 0,
                    gpu_peak_reserved_bytes: 0,
                    gpu_name: "none".to_owned(),
                    runtime_revision: "fake".to_owned(),
                    model_revision: "fake".to_owned(),
                    mastering: None,
                },
                existing_mastered_sha256: Vec::new(),
                existing_perceptual_fingerprint_sha256: Vec::new(),
            })
            .expect("injected QA result");
        assert!(
            validate_assessment(
                &injected_assessment,
                &sha('6'),
                &policy,
                &policy_sha256,
                false,
            )
            .is_err(),
            "a fake QA adapter cannot pass while skipping format"
        );

        let mut failed_without_failed_check = one_shot.clone();
        failed_without_failed_check.passed = false;
        failed_without_failed_check.metrics = None;
        failed_without_failed_check.artifact_closure = None;
        let failed_without_failed_check =
            finalize_sfx_technical_assessment(failed_without_failed_check)
                .expect("failed assessment without check");
        assert!(
            validate_assessment_identity(&failed_without_failed_check, &sha('6')).is_err(),
            "a failed assessment must project at least one failed check and code"
        );

        let mut looping = one_shot;
        looping.checks[12].status = SfxTechnicalCheckStatus::NotApplicable;
        looping.checks[13].status = SfxTechnicalCheckStatus::Passed;
        looping.checks[14].status = SfxTechnicalCheckStatus::Passed;
        let looping = finalize_sfx_technical_assessment(looping).expect("loop assessment");
        validate_assessment(&looping, &sha('6'), &policy, &policy_sha256, true)
            .expect("loop applicability");
    }

    #[test]
    fn optional_human_notes_and_shared_batch_budget_match_the_wire_contract() {
        let mut optional_notes = submission();
        optional_notes.notes.clear();
        validate_human_submission(&optional_notes).expect("passing review may omit optional notes");
        for control in ['\t', '\n', '\r', '\u{007f}', '\u{0085}'] {
            let mut unsafe_notes = submission();
            unsafe_notes.notes = format!("unsafe{control}notes");
            assert!(
                validate_human_submission(&unsafe_notes).is_err(),
                "Rust must reject control U+{:04X} like Ajv and Desktop",
                u32::from(control)
            );
        }
        let mut astral_limit = submission();
        astral_limit.notes = "🥁".repeat(1_000);
        validate_human_submission(&astral_limit).expect("1000 Unicode scalar values");
        astral_limit.notes.push('🥁');
        assert!(validate_human_submission(&astral_limit).is_err());
        let mut other_emoji = submission();
        other_emoji.recognizable_event = false;
        other_emoji.commercial_readiness = SfxCommercialReadiness::NotReady;
        other_emoji.rejection_codes = vec![SfxHumanRejectionCode::OtherDescribed];
        other_emoji.notes = "🥁".repeat(4);
        assert!(validate_human_submission(&other_emoji).is_err());
        other_emoji.notes = "🥁".repeat(8);
        validate_human_submission(&other_emoji)
            .expect("other_described requires eight Unicode scalars, not UTF-16 units");
        assert_eq!(MAX_REVIEW_BATCHES, 1_024);
    }

    #[test]
    fn denominator_retains_runtime_technical_and_human_failures() {
        let mut technical = runtime_candidate(2, false);
        technical.state = SfxReviewCandidateState::TechnicalRejected;
        technical.terminal_error_code = None;
        technical.technical_assessment =
            Some(assessment(2, Some(SfxTechnicalFailureCode::DuplicateAudio)));
        technical.artifact_closure = technical
            .technical_assessment
            .as_ref()
            .and_then(|value| value.artifact_closure.clone());

        let mut human = runtime_candidate(3, false);
        let passed = assessment(3, None);
        human.state = SfxReviewCandidateState::HumanReviewed;
        human.terminal_error_code = None;
        human.artifact_closure = passed.artifact_closure.clone();
        human.technical_assessment = Some(passed);
        let mut failed_submission = submission();
        failed_submission.candidate_fingerprint_sha256 = sha('9');
        failed_submission.pleasant_and_safe = false;
        failed_submission.commercial_readiness = SfxCommercialReadiness::NotReady;
        failed_submission.rejection_codes = vec![SfxHumanRejectionCode::PiercingOrHarsh];
        human.reviews.push(SfxHumanReviewRevisionV1 {
            submission: failed_submission,
            submission_sha256: sha('a'),
            created_at: "2026-08-15T00:00:00Z".to_owned(),
            human_passed: false,
            review_sha256: sha('b'),
        });
        human.current_review_sha256 = Some(sha('b'));

        let batch = SfxReviewBatchRecordV1 {
            request_id: "request-01".to_owned(),
            request_fingerprint_sha256: sha('1'),
            intent_id: "intent-01".to_owned(),
            intent_sha256: sha('2'),
            category: SfxCategory::Ui,
            expected_candidate_count: 4,
            candidates: vec![
                runtime_candidate(0, false),
                runtime_candidate(1, true),
                technical,
                human,
            ],
            blind_package: None,
            summary: empty_summary(4),
        };
        let summary = recompute_summary(&batch).expect("summary");
        assert_eq!(summary.observed_candidate_count, 4);
        assert_eq!(summary.runtime_failure_count, 1);
        assert_eq!(summary.runtime_cancelled_count, 1);
        assert_eq!(summary.technical_rejection_count, 1);
        assert_eq!(summary.duplicate_count, 1);
        assert_eq!(summary.human_fail_count, 1);
        assert_eq!(summary.machine_false_reassurance_count, 1);
        assert_eq!(summary.severe_failure_count, 1);
        assert!(!summary.qualification_granted);
    }

    #[test]
    fn blind_package_is_deterministic_and_public_projection_has_no_sensitive_fields() {
        let passed = assessment(0, None);
        let candidate = SfxReviewCandidateRecordV1 {
            candidate_index: 1,
            loop_expected: false,
            candidate_fingerprint_sha256: sha('6'),
            prompt_plan_sha256: sha('2'),
            capability_sha256: sha('3'),
            job_id: "private-job-id".to_owned(),
            state: SfxReviewCandidateState::AwaitingHumanReview,
            terminal_error_code: None,
            technical_assessment: Some(passed.clone()),
            artifact_closure: passed.artifact_closure,
            reviews: Vec::new(),
            current_review_sha256: None,
        };
        let first = build_blind_package(
            "request-01",
            &sha('1'),
            "policy-01",
            &sha('9'),
            std::slice::from_ref(&candidate),
        )
        .expect("package")
        .expect("eligible");
        let second = build_blind_package(
            "request-01",
            &sha('1'),
            "policy-01",
            &sha('9'),
            &[candidate],
        )
        .expect("package")
        .expect("eligible");
        assert_eq!(first.public, second.public);
        let public = serde_json::to_string(&first.public).expect("public JSON");
        for forbidden in [
            "answerKey",
            "relativePath",
            "private-job-id",
            "provider",
            "prompt",
            "seed",
        ] {
            assert!(!public.contains(forbidden), "{forbidden}");
        }
        assert!(!first.public.qualification_granted);
    }

    #[test]
    fn human_validation_is_human_only_and_rejects_contradictions() {
        let valid = submission();
        validate_human_submission(&valid).expect("valid human pass");
        let mut machine = valid.clone();
        machine.reviewer_kind = "ai".to_owned();
        assert_eq!(
            validate_human_submission(&machine)
                .expect_err("machine")
                .code,
            SfxCandidateReviewErrorCode::ReviewerInvalid
        );
        let mut contradiction = valid.clone();
        contradiction.recognizable_event = false;
        assert!(validate_human_submission(&contradiction).is_err());
        let mut unusable = valid;
        unusable.preferred_variant = SfxPreferredVariant::BothUnusable;
        assert!(validate_human_submission(&unusable).is_err());

        let mut incompatible_id = submission();
        incompatible_id.reviewer_id = "Reviewer:01".to_owned();
        assert!(validate_human_submission(&incompatible_id).is_err());

        let mut whitespace_other = submission();
        whitespace_other.recognizable_event = false;
        whitespace_other.commercial_readiness = SfxCommercialReadiness::NotReady;
        whitespace_other.rejection_codes = vec![SfxHumanRejectionCode::OtherDescribed];
        whitespace_other.notes = "        ".to_owned();
        assert!(validate_human_submission(&whitespace_other).is_err());
    }

    #[test]
    fn forged_summary_is_rejected_from_the_durable_extension() {
        let mut batch = SfxReviewBatchRecordV1 {
            request_id: "request-01".to_owned(),
            request_fingerprint_sha256: sha('1'),
            intent_id: "intent-01".to_owned(),
            intent_sha256: sha('2'),
            category: SfxCategory::Ui,
            expected_candidate_count: 2,
            candidates: vec![runtime_candidate(0, false), runtime_candidate(1, true)],
            blind_package: None,
            summary: empty_summary(2),
        };
        batch.summary = recompute_summary(&batch).expect("summary");
        let mut extension = SfxCandidateReviewExtensionV1 {
            schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
            policy_id: "policy-01".to_owned(),
            policy_sha256: sha('9'),
            batches: BTreeMap::from([(batch.request_id.clone(), batch)]),
            events: Vec::new(),
            event_count: 0,
            event_head_sha256: None,
        };
        append_event(
            &mut extension,
            SfxReviewEventKind::BatchSynchronized,
            "request-01",
            None,
            None,
            "2026-08-15T00:00:00Z",
        )
        .expect("batch event");
        validate_extension(&extension).expect("valid extension");
        extension
            .batches
            .get_mut("request-01")
            .expect("batch")
            .summary
            .runtime_failure_count = 0;
        assert_eq!(
            validate_extension(&extension)
                .expect_err("forged summary")
                .code,
            SfxCandidateReviewErrorCode::Tamper
        );
    }

    fn human_review_fixture_service() -> (
        SfxCandidateReviewService,
        SfxHumanReviewSubmissionV1,
        Arc<ReviewMemoryStore>,
    ) {
        let passed = assessment(0, None);
        let eligible = SfxReviewCandidateRecordV1 {
            candidate_index: 1,
            loop_expected: false,
            candidate_fingerprint_sha256: sha('6'),
            prompt_plan_sha256: sha('2'),
            capability_sha256: sha('3'),
            job_id: "review-job-1".to_owned(),
            state: SfxReviewCandidateState::AwaitingHumanReview,
            terminal_error_code: None,
            technical_assessment: Some(passed.clone()),
            artifact_closure: passed.artifact_closure,
            reviews: Vec::new(),
            current_review_sha256: None,
        };
        let failed = runtime_candidate(1, false);
        let candidates = vec![eligible, failed];
        let blind_package = build_blind_package(
            "request-01",
            &sha('1'),
            "timbre-sfx-technical-qa-v1",
            &sha('9'),
            &candidates,
        )
        .expect("blind package");
        let mut batch = SfxReviewBatchRecordV1 {
            request_id: "request-01".to_owned(),
            request_fingerprint_sha256: sha('1'),
            intent_id: "intent-01".to_owned(),
            intent_sha256: sha('2'),
            category: SfxCategory::Ui,
            expected_candidate_count: 2,
            candidates,
            blind_package,
            summary: empty_summary(2),
        };
        batch.summary = recompute_summary(&batch).expect("summary");
        let mut extension = SfxCandidateReviewExtensionV1 {
            schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
            policy_id: "timbre-sfx-technical-qa-v1".to_owned(),
            policy_sha256: sha('9'),
            batches: BTreeMap::from([(batch.request_id.clone(), batch)]),
            events: Vec::new(),
            event_count: 0,
            event_head_sha256: None,
        };
        append_event(
            &mut extension,
            SfxReviewEventKind::BatchSynchronized,
            "request-01",
            None,
            None,
            "2026-08-15T00:00:01Z",
        )
        .expect("batch event");
        let package = extension
            .batches
            .get("request-01")
            .and_then(|batch| batch.blind_package.as_ref())
            .expect("private package")
            .public
            .clone();
        let slot = package.slots.first().expect("slot").clone();
        let mut document = ProjectDocument::empty(
            ProjectId::parse("550e8400-e29b-41d4-a716-446655440001").expect("project id"),
            "SFX review CAS fixture",
            "2026-08-15T00:00:00Z",
        )
        .expect("project");
        set_extension(&mut document, &extension, "2026-08-15T00:00:01Z").expect("review extension");
        let store = Arc::new(ReviewMemoryStore {
            document: Mutex::new(document),
        });
        let output = std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("sfx-review-cas-tests");
        let generation = GenerationService::new_for_tests_without_model_runtime_admission(
            Arc::new(NoopEngine),
            output,
            store.clone(),
        )
        .expect("generation service");
        let policy: SfxTechnicalQaPolicyV1 = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../schemas/sfx/profiles/sfx-technical-qa-policy.v1.json"
        )))
        .expect("policy");
        let service = SfxCandidateReviewService {
            generation,
            store: store.clone(),
            qa: Arc::new(UnusedQa),
            artifact_reader: Arc::new(UnusedReader),
            policy,
            policy_sha256: sha('9'),
            clock: Arc::new(FixedClock),
        };
        let mut review = submission();
        review.review_id = "human-review-cas-01".to_owned();
        review.package_id = package.package_id;
        review.package_sha256 = package.package_sha256;
        review.slot_id = slot.slot_id;
        review.candidate_fingerprint_sha256 = slot.candidate_fingerprint_sha256;
        review.variant_a_sha256 = slot.variant_a.artifact_sha256;
        review.variant_b_sha256 = slot.variant_b.artifact_sha256;
        (service, review, store)
    }

    #[test]
    fn fifty_way_human_review_is_one_logical_revision_and_supersede_is_append_only() {
        let (service, review, _store) = human_review_fixture_service();
        let barrier = Arc::new(Barrier::new(50));
        let handles = (0..50)
            .map(|_| {
                let service = service.clone();
                let review = review.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    service.submit_human_review(review).expect("review")
                })
            })
            .collect::<Vec<_>>();
        let results = handles
            .into_iter()
            .map(|handle| handle.join().expect("join"))
            .collect::<Vec<_>>();
        assert!(results.iter().all(|batch| {
            batch.summary.human_reviewed_count == 1
                && batch.summary.human_pass_count == 1
                && batch.candidates.iter().any(|candidate| {
                    candidate.human_review_revision_count == 1
                        && candidate.human_review_sha256.is_some()
                })
        }));

        let mut conflicting = review.clone();
        conflicting.notes = "different bytes under the same review id".to_owned();
        assert_eq!(
            service
                .submit_human_review(conflicting)
                .expect_err("conflicting id")
                .code,
            SfxCandidateReviewErrorCode::Conflict
        );

        let current = service.get_batch("request-01").expect("current");
        let reviewed = current
            .candidates
            .iter()
            .find(|candidate| candidate.human_review_sha256.is_some())
            .expect("reviewed candidate");
        let mut correction = review;
        correction.review_id = "human-review-cas-02".to_owned();
        correction.revision = 2;
        correction.supersedes_review_sha256 = reviewed.human_review_sha256.clone();
        let corrected = service
            .submit_human_review(correction)
            .expect("append correction");
        assert!(corrected.candidates.iter().any(|candidate| {
            candidate.human_review_revision_count == 2
                && candidate.human_review_sha256 != reviewed.human_review_sha256
        }));
    }

    fn reviewed_extension() -> SfxCandidateReviewExtensionV1 {
        let (service, review, store) = human_review_fixture_service();
        service.submit_human_review(review).expect("human review");
        let document = store.document.lock().expect("document").clone();
        decode_extension(&document).expect("review extension")
    }

    pub(crate) fn postproduction_reviewed_source_fixture()
    -> (ProjectDocument, SfxReviewedSourceProjectionV1) {
        let (service, review, store) = human_review_fixture_service();
        service.submit_human_review(review).expect("human review");
        let document = store.document.lock().expect("document").clone();
        let extension = decode_extension(&document).expect("review extension");
        let batch = extension.batches.get("request-01").expect("batch");
        let candidate = batch.candidates.first().expect("candidate");
        let assessment = candidate
            .technical_assessment
            .as_ref()
            .expect("technical assessment");
        let closure = candidate.artifact_closure.as_ref().expect("closure");
        let review = candidate.reviews.last().expect("review");
        let package = batch.blind_package.as_ref().expect("package");
        let answer = package.answer_key.first().expect("answer");
        let artifact_kind = match review.submission.preferred_variant {
            SfxPreferredVariant::A => answer.variant_a_kind,
            SfxPreferredVariant::B => answer.variant_b_kind,
            _ => SfxBlindVariantKind::Raw,
        };
        let (artifact_kind, artifact) = match artifact_kind {
            SfxBlindVariantKind::Raw => (SfxReviewedArtifactKind::Raw, closure.raw.clone()),
            SfxBlindVariantKind::Mastered => (
                SfxReviewedArtifactKind::Mastered,
                SfxManagedArtifactRefV1 {
                    relative_path: closure.mastered.relative_path.clone(),
                    sha256: closure.mastered.sha256.clone(),
                },
            ),
        };
        let intent: crate::SfxProductionIntentV1 = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/sfx/sfx-production-intent.valid.v1.json"
        )))
        .expect("intent");
        (
            document,
            SfxReviewedSourceProjectionV1 {
                schema_version: SFX_REVIEW_SCHEMA_VERSION.to_owned(),
                request_id: batch.request_id.clone(),
                request_fingerprint_sha256: batch.request_fingerprint_sha256.clone(),
                intent,
                intent_sha256: batch.intent_sha256.clone(),
                candidate_fingerprint_sha256: candidate.candidate_fingerprint_sha256.clone(),
                technical_assessment_sha256: assessment.assessment_sha256.clone(),
                human_review_sha256: review.review_sha256.clone(),
                artifact_kind,
                artifact,
                artifact_closure: closure.clone(),
                purpose: SfxReviewedSourcePurpose::Layer,
                qualification_granted: false,
            },
        )
    }

    fn rechain_events(extension: &mut SfxCandidateReviewExtensionV1) {
        let mut previous = None;
        for (index, event) in extension.events.iter_mut().enumerate() {
            event.sequence = u32::try_from(index).expect("event index") + 1;
            event.previous_event_sha256 = previous;
            event.event_id.clear();
            event.event_sha256.clear();
            event.event_id = review_event_id(event).expect("event id");
            event.event_sha256 = review_event_sha256(event).expect("event hash");
            previous = Some(event.event_sha256.clone());
        }
        extension.event_count = u32::try_from(extension.events.len()).expect("event count");
        extension.event_head_sha256 = previous;
    }

    fn rehash_first_review(extension: &mut SfxCandidateReviewExtensionV1) {
        let candidate = extension
            .batches
            .get_mut("request-01")
            .and_then(|batch| batch.candidates.first_mut())
            .expect("candidate");
        let review = candidate.reviews.first_mut().expect("review");
        review.submission_sha256 = hash(&review.submission, "submission").expect("submission hash");
        review.review_sha256 = review_revision_sha256(review).expect("review hash");
        candidate.current_review_sha256 = Some(review.review_sha256.clone());
        for event in &mut extension.events {
            if event.kind == SfxReviewEventKind::HumanReviewAppended {
                event.review_sha256 = Some(review.review_sha256.clone());
            }
        }
        rechain_events(extension);
    }

    #[test]
    fn restart_rejects_rehashed_human_review_package_slot_and_variant_substitution() {
        for case in 0..5 {
            let mut extension = reviewed_extension();
            let submission = &mut extension
                .batches
                .get_mut("request-01")
                .and_then(|batch| batch.candidates.first_mut())
                .and_then(|candidate| candidate.reviews.first_mut())
                .expect("review")
                .submission;
            match case {
                0 => submission.package_id = "sfx-review-package-substituted".to_owned(),
                1 => submission.package_sha256 = sha('a'),
                2 => submission.slot_id = "slot-substituted".to_owned(),
                3 => submission.variant_a_sha256 = sha('f'),
                4 => submission.variant_b_sha256 = sha('0'),
                _ => unreachable!(),
            }
            rehash_first_review(&mut extension);
            let code = validate_extension(&extension)
                .expect_err("rehashed package substitution")
                .code;
            assert!(
                matches!(
                    code,
                    SfxCandidateReviewErrorCode::Tamper | SfxCandidateReviewErrorCode::StalePackage
                ),
                "case {case}: {code:?}"
            );
        }
    }

    #[test]
    fn restart_rejects_edited_deleted_or_orphaned_review_events() {
        let valid = reviewed_extension();
        validate_extension(&valid).expect("valid reviewed extension");

        let mut deleted_review_event = valid.clone();
        deleted_review_event.events.pop();
        rechain_events(&mut deleted_review_event);
        assert!(validate_extension(&deleted_review_event).is_err());

        let mut deleted_batch_event = valid.clone();
        deleted_batch_event.events.remove(0);
        rechain_events(&mut deleted_batch_event);
        assert!(validate_extension(&deleted_batch_event).is_err());

        let mut edited = valid.clone();
        edited.events[1].created_at = "2026-08-15T00:00:04Z".to_owned();
        rechain_events(&mut edited);
        assert!(validate_extension(&edited).is_err());

        let mut orphan = valid.clone();
        orphan.events[1].request_id = "missing-request".to_owned();
        rechain_events(&mut orphan);
        assert!(validate_extension(&orphan).is_err());

        let mut wrong_kind = valid.clone();
        wrong_kind.events[1].kind = SfxReviewEventKind::BatchSynchronized;
        wrong_kind.events[1].candidate_fingerprint_sha256 = None;
        wrong_kind.events[1].review_sha256 = None;
        rechain_events(&mut wrong_kind);
        assert!(validate_extension(&wrong_kind).is_err());

        let mut forged_id = valid;
        forged_id.events[1].event_id = "sfx-review-event-forged".to_owned();
        assert!(validate_extension(&forged_id).is_err());
    }
}
