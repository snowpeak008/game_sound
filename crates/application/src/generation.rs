use std::{
    collections::{BTreeMap, HashMap},
    fmt::{Display, Formatter},
    path::PathBuf,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Deserializer, Serialize};
use timbre_domain::{
    AssetId, ExtensionValue, ProjectAsset, ProjectAssetKind, ProjectDocument, RightsRecordId,
};

use crate::sfx_generation_entry::{
    SfxProductionCandidateRecordV1, SfxProductionLedgerBatchOutcome,
};
use crate::{
    ArtifactDeliveryError, ArtifactDeliveryPort, DeliveredArtifact, JobContext,
    ModelRuntimeCapability, ModelRuntimeError, ModelRuntimePort,
    MusicArrangementPreSpawnAdmissionFailure, MusicArrangementPreSpawnAdmissionPort,
    MusicJobSubmission, ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError,
    ProjectDocumentStorePort, SystemInteractionAssetPersistenceError,
    SystemInteractionProjectAssetRegistrarPort, SystemInteractionProjectAssetRegistration,
    SystemInteractionReviewedCandidateAssetLineageV1,
    SystemInteractionReviewedCandidateAssetRegistrarPort, ValidatedProjectDocument,
};

const MUSIC_PROMPT_MAX_CHARS: usize = 1_200;
const MUSIC_LYRICS_MAX_CHARS: usize = 4_096;
const SFX_TEXT_MAX_CHARS: usize = 1_200;
const MUSIC_DURATION_MIN_SECONDS: f64 = 1.0;
const MUSIC_DURATION_MAX_SECONDS: f64 = 600.0;
const SFX_DURATION_MIN_SECONDS: f64 = 0.05;
const SFX_DURATION_MAX_SECONDS: f64 = 120.0;
const MAX_STEPS: u32 = 200;
const MAX_GUIDANCE: f64 = 30.0;
const MAX_SFX_SEED: u64 = 2_147_483_647;
const GENERATION_EXTENSION_KEY: &str = "timbre.generation";
const ARRANGEMENT_PRE_SPAWN_FAILED_STAGE: &str = "pre_spawn_failed";
const PROJECT_DOCUMENT_CAS_RETRY_LIMIT: usize = 4;
const INSTRUMENT_LAYER_GAIN_MIN_DB: f64 = -24.0;
const INSTRUMENT_LAYER_GAIN_MAX_DB: f64 = 0.0;

pub const INSTRUMENT_LAYER_PRESETS: [&str; 5] = [
    "warm-underscore",
    "epic-orchestral",
    "atmospheric-shimmer",
    "organic-rhythm",
    "sacred-choral",
];

static NEXT_JOB_SEQUENCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstrumentLayer {
    pub preset: String,
    #[serde(default = "default_layer_gain_db")]
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicGenerationParams {
    pub prompt: String,
    #[serde(default = "default_music_lyrics")]
    pub lyrics: String,
    #[serde(default = "default_instrumental")]
    pub instrumental: bool,
    #[serde(default = "default_music_duration_seconds")]
    pub duration_seconds: f64,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_music_steps")]
    pub steps: u32,
    #[serde(default = "default_music_guidance")]
    pub guidance: f64,
    #[serde(default = "default_bpm")]
    pub bpm: Option<u16>,
    #[serde(default = "default_key")]
    pub key: String,
    #[serde(default = "default_structure")]
    pub structure: String,
    #[serde(default)]
    pub instrument_layer: Option<InstrumentLayer>,
    #[serde(default)]
    pub lm_thinking: bool,
}

impl Default for MusicGenerationParams {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            lyrics: default_music_lyrics(),
            instrumental: default_instrumental(),
            duration_seconds: default_music_duration_seconds(),
            seed: default_seed(),
            steps: default_music_steps(),
            guidance: default_music_guidance(),
            bpm: default_bpm(),
            key: default_key(),
            structure: default_structure(),
            instrument_layer: None,
            lm_thinking: false,
        }
    }
}

impl MusicGenerationParams {
    /// Validates the shared GUI/MCP music request contract.
    ///
    /// # Errors
    ///
    /// Returns the first invalid field with a stable application error code.
    pub fn validate(&self) -> Result<(), GenerationError> {
        validate_text("prompt", &self.prompt, MUSIC_PROMPT_MAX_CHARS, false)?;
        validate_music_lyrics(&self.lyrics)?;
        // Instrumental requests intentionally allow non-empty singable lyrics. The worker's
        // explicit instrumental flag controls whether those lyrics are voiced.
        if !self.instrumental && !self.lm_thinking {
            return Err(GenerationError::invalid(
                "lmThinking",
                "must be enabled for every vocal or choir request",
            ));
        }
        validate_finite_range(
            "durationSeconds",
            self.duration_seconds,
            MUSIC_DURATION_MIN_SECONDS,
            MUSIC_DURATION_MAX_SECONDS,
        )?;
        validate_seed("seed", self.seed, u64::MAX)?;
        validate_steps(self.steps)?;
        validate_finite_range("guidance", self.guidance, 0.0, MAX_GUIDANCE)?;
        if let Some(bpm) = self.bpm
            && !(30..=300).contains(&bpm)
        {
            return Err(GenerationError::invalid(
                "bpm",
                "must be between 30 and 300",
            ));
        }
        validate_text("key", &self.key, 40, false)?;
        if self.structure.len() > 2
            || !self.structure.bytes().all(|byte| byte.is_ascii_digit())
            || self
                .structure
                .parse::<u8>()
                .map_or(true, |value| value == 0)
        {
            return Err(GenerationError::invalid(
                "structure",
                "must be an integer string between 1 and 99",
            ));
        }
        if let Some(layer) = &self.instrument_layer {
            if !INSTRUMENT_LAYER_PRESETS.contains(&layer.preset.as_str()) {
                return Err(GenerationError::invalid(
                    "instrumentLayer.preset",
                    format!("must be one of: {}", INSTRUMENT_LAYER_PRESETS.join(", ")),
                ));
            }
            validate_finite_range(
                "instrumentLayer.gainDb",
                layer.gain_db,
                INSTRUMENT_LAYER_GAIN_MIN_DB,
                INSTRUMENT_LAYER_GAIN_MAX_DB,
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteringMetrics {
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub clip_sample_count: u64,
    pub sub_bass_ratio: f64,
    pub body_ratio: f64,
    pub presence_ratio: f64,
    pub harsh_band_ratio: f64,
    pub harsh_center_hz: f64,
    pub dominant_frequency_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxMasteringProfile {
    GeneralTransparent,
    UiTonalSoft,
    MagicEnergy,
    ProjectileWhoosh,
    ImpactHeavy,
    MaterialBright,
    AmbienceNatural,
    FoleyNatural,
    LowFrequencyCinematic,
}

impl SfxMasteringProfile {
    pub const ALL: [Self; 9] = [
        Self::GeneralTransparent,
        Self::UiTonalSoft,
        Self::MagicEnergy,
        Self::ProjectileWhoosh,
        Self::ImpactHeavy,
        Self::MaterialBright,
        Self::AmbienceNatural,
        Self::FoleyNatural,
        Self::LowFrequencyCinematic,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GeneralTransparent => "general_transparent",
            Self::UiTonalSoft => "ui_tonal_soft",
            Self::MagicEnergy => "magic_energy",
            Self::ProjectileWhoosh => "projectile_whoosh",
            Self::ImpactHeavy => "impact_heavy",
            Self::MaterialBright => "material_bright",
            Self::AmbienceNatural => "ambience_natural",
            Self::FoleyNatural => "foley_natural",
            Self::LowFrequencyCinematic => "low_frequency_cinematic",
        }
    }

    /// Returns the immutable v1 profile fingerprint shared with the offline Python registry.
    /// A profile change requires a new policy/contract version; it cannot silently reuse a v1 ID.
    #[must_use]
    pub const fn fingerprint_sha256(self) -> &'static str {
        match self {
            Self::GeneralTransparent => {
                "0bf0d02e67fdb5b37777199f26f0fa28f371761c71e7972801d3d50a9ee76af3"
            }
            Self::UiTonalSoft => "7be83c795504dc1e55a0ce5fe7028d09db1f0abcfc85935bb1ddb21dca46ec79",
            Self::MagicEnergy => "b06cccec3722d5e954f72f4d9fabe1734dd94f1fea24b75cbbafe907f4d9d472",
            Self::ProjectileWhoosh => {
                "4d89d0ac9262d5a825f2ebf073db07711d743d8ac6074c8fe22cfac7630c43d3"
            }
            Self::ImpactHeavy => "11d3295b97cad784bde6c5b5733098258437b0ef29afaf1d2e8cfd5edc8e34f9",
            Self::MaterialBright => {
                "a14cf089c9510eca5813f078f1a601ae62af4f49b728c7ee226499df1291d495"
            }
            Self::AmbienceNatural => {
                "7255f6c7d23ca18a0d8d2646f18108dd7bae57d4ec838b7aabc908df14ff8549"
            }
            Self::FoleyNatural => {
                "6512321df1bd25411a85779cd583dcc9253e38c56fab9fbcec60e941083eb1e8"
            }
            Self::LowFrequencyCinematic => {
                "b1f9eb18367cd6b7ecdf0ed540956b7991dc7eecad93e27f63341d0938087fc2"
            }
        }
    }
}

impl Default for SfxMasteringProfile {
    fn default() -> Self {
        Self::GeneralTransparent
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxMasteringReport {
    pub policy_version: String,
    pub profile: SfxMasteringProfile,
    pub profile_fingerprint: String,
    pub raw_wav_path: PathBuf,
    pub raw_sha256: String,
    pub mastered_sha256: String,
    pub audit_json_path: PathBuf,
    pub audit_sha256: String,
    pub raw_metrics: SfxMasteringMetrics,
    pub final_metrics: SfxMasteringMetrics,
    pub action_count: u32,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SfxGenerationParams {
    pub prompt: String,
    #[serde(default = "default_sfx_negative")]
    pub negative: String,
    #[serde(default = "default_sfx_duration_seconds")]
    pub duration_seconds: f64,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_steps")]
    pub steps: u32,
    #[serde(default = "default_guidance")]
    pub cfg: f64,
    #[serde(default)]
    pub mastering_profile: SfxMasteringProfile,
}

impl Default for SfxGenerationParams {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            negative: default_sfx_negative(),
            duration_seconds: default_sfx_duration_seconds(),
            seed: default_seed(),
            steps: default_steps(),
            cfg: default_guidance(),
            mastering_profile: SfxMasteringProfile::default(),
        }
    }
}

impl SfxGenerationParams {
    /// Validates the shared GUI/MCP sound-effect request contract.
    ///
    /// # Errors
    ///
    /// Returns the first invalid field with a stable application error code.
    pub fn validate(&self) -> Result<(), GenerationError> {
        validate_safe_sfx_text("prompt", &self.prompt, false)?;
        // An empty string is the explicit worker-wire representation of an omitted unsupported
        // negative prompt; the Python worker converts it to `None` before model invocation.
        validate_safe_sfx_text("negative", &self.negative, true)?;
        validate_finite_range(
            "durationSeconds",
            self.duration_seconds,
            SFX_DURATION_MIN_SECONDS,
            SFX_DURATION_MAX_SECONDS,
        )?;
        validate_seed("seed", self.seed, MAX_SFX_SEED)?;
        validate_steps(self.steps)?;
        validate_finite_range("cfg", self.cfg, 0.0, MAX_GUIDANCE)
    }
}

fn default_music_lyrics() -> String {
    "[Instrumental]".to_owned()
}

const fn default_instrumental() -> bool {
    true
}

const fn default_music_duration_seconds() -> f64 {
    10.0
}

const fn default_sfx_duration_seconds() -> f64 {
    2.7
}

const fn default_seed() -> u64 {
    1
}

const fn default_music_steps() -> u32 {
    64
}

const fn default_music_guidance() -> f64 {
    8.0
}

const fn default_layer_gain_db() -> f64 {
    -6.0
}

const fn default_steps() -> u32 {
    8
}

const fn default_guidance() -> f64 {
    1.0
}

const fn default_bpm() -> Option<u16> {
    Some(112)
}

fn default_key() -> String {
    "D minor".to_owned()
}

fn default_structure() -> String {
    "4".to_owned()
}

fn default_sfx_negative() -> String {
    "speech, music".to_owned()
}

fn validate_text(
    field: &'static str,
    value: &str,
    max_chars: usize,
    allow_empty: bool,
) -> Result<(), GenerationError> {
    let trimmed = value.trim();
    if !allow_empty && trimmed.is_empty() {
        return Err(GenerationError::invalid(field, "must not be empty"));
    }
    if value.chars().count() > max_chars {
        return Err(GenerationError::invalid(
            field,
            format!("must contain at most {max_chars} characters"),
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(GenerationError::invalid(
            field,
            "must not contain control characters",
        ));
    }
    Ok(())
}

fn validate_music_lyrics(value: &str) -> Result<(), GenerationError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(GenerationError::invalid("lyrics", "must not be empty"));
    }
    if value.chars().count() > MUSIC_LYRICS_MAX_CHARS {
        return Err(GenerationError::invalid(
            "lyrics",
            format!("must contain at most {MUSIC_LYRICS_MAX_CHARS} characters"),
        ));
    }
    if value
        .chars()
        .any(|character| character.is_control() && !matches!(character, '\n' | '\r'))
    {
        return Err(GenerationError::invalid(
            "lyrics",
            "must not contain control characters other than line breaks",
        ));
    }
    Ok(())
}

fn validate_safe_sfx_text(
    field: &'static str,
    value: &str,
    allow_empty: bool,
) -> Result<(), GenerationError> {
    validate_text(field, value, SFX_TEXT_MAX_CHARS, allow_empty)?;
    let bytes = value.as_bytes();
    let looks_like_absolute_windows_path = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    if looks_like_absolute_windows_path
        || value.starts_with('/')
        || value.starts_with("\\\\")
        || value.contains("http://")
        || value.contains("https://")
        || value.contains("../")
        || value.contains("..\\")
        || value.chars().any(|character| ";&|$<>".contains(character))
    {
        return Err(GenerationError::invalid(
            field,
            "contains a path, URL, or command delimiter forbidden by the SFX schema",
        ));
    }
    Ok(())
}

fn validate_finite_range(
    field: &'static str,
    value: f64,
    minimum: f64,
    maximum: f64,
) -> Result<(), GenerationError> {
    if !value.is_finite() || !(minimum..=maximum).contains(&value) {
        return Err(GenerationError::invalid(
            field,
            format!("must be finite and between {minimum} and {maximum}"),
        ));
    }
    Ok(())
}

fn validate_seed(field: &'static str, seed: u64, maximum: u64) -> Result<(), GenerationError> {
    if seed == 0 || seed > maximum {
        return Err(GenerationError::invalid(
            field,
            format!("must be between 1 and {maximum}"),
        ));
    }
    Ok(())
}

fn is_lower_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn is_arrangement_submission_id(value: &str) -> bool {
    value.starts_with("music-candidate-")
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn validate_steps(steps: u32) -> Result<(), GenerationError> {
    if !(1..=MAX_STEPS).contains(&steps) {
        return Err(GenerationError::invalid(
            "steps",
            format!("must be between 1 and {MAX_STEPS}"),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct JobId(String);

impl JobId {
    fn next() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis());
        let sequence = NEXT_JOB_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Self(format!("timbre-{timestamp:x}-{sequence:x}"))
    }

    /// Parses an external job identifier.
    ///
    /// # Errors
    ///
    /// Returns an error when the identifier cannot be passed safely to a worker.
    pub fn parse(value: impl Into<String>) -> Result<Self, GenerationError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 128
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(GenerationError::invalid(
                "jobId",
                "contains unsupported characters",
            ));
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for JobId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for JobId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GenerationJobKind {
    Music,
    Sfx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobStatus {
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobResult {
    pub wav_path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_artifact: Option<DeliveredArtifact>,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
    pub frames: u64,
    pub bytes: u64,
    pub sha256: String,
    pub engine: String,
    pub elapsed_seconds: f64,
    pub generation_seconds: f64,
    pub gpu_peak_allocated_bytes: u64,
    pub gpu_peak_reserved_bytes: u64,
    pub gpu_name: String,
    pub runtime_revision: String,
    pub model_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastering: Option<SfxMasteringReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobState {
    pub job_id: JobId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<JobContext>,
    pub kind: GenerationJobKind,
    pub status: JobStatus,
    pub progress: f64,
    pub stage: String,
    pub result: Option<JobResult>,
    pub error: Option<JobError>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectAssetOverview {
    pub asset_id: AssetId,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectOverview {
    /// Read-only authoritative project identity. Desktop needs this value to construct the
    /// strict public v2 music request; it is not a generation parameter and cannot be chosen by
    /// the caller.
    pub project_id: String,
    pub display_name: String,
    pub revision: u64,
    pub generated_assets: Vec<ProjectAssetOverview>,
    pub recent_job: Option<JobState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "params", rename_all = "camelCase")]
pub enum EngineGenerationInput {
    Music(MusicGenerationParams),
    Sfx(SfxGenerationParams),
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerationEngineRequest {
    pub job_id: JobId,
    pub output_path: PathBuf,
    pub input: EngineGenerationInput,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineProgress {
    pub fraction: f64,
    pub stage: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GenerationEngineResult {
    pub wav_path: PathBuf,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub sample_width_bits: u16,
    pub frames: u64,
    pub bytes: u64,
    pub sha256: String,
    pub engine: String,
    pub elapsed_seconds: f64,
    pub generation_seconds: f64,
    pub gpu_peak_allocated_bytes: u64,
    pub gpu_peak_reserved_bytes: u64,
    pub gpu_name: String,
    pub runtime_revision: String,
    pub model_revision: String,
    pub mastering: Option<SfxMasteringReport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationEngineErrorKind {
    InvalidRequest,
    Io,
    Protocol,
    Worker,
    ProcessExit,
    Cancelled,
    Timeout,
    OutOfMemory,
    InvalidOutput,
    ModelPackNotInstalled,
    ModelPackInvalid,
    ModelPackIncompatible,
    ModelPackIoError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationEngineError {
    pub kind: GenerationEngineErrorKind,
    pub message: String,
}

impl GenerationEngineError {
    #[must_use]
    pub fn new(kind: GenerationEngineErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self.kind {
            GenerationEngineErrorKind::InvalidRequest => "ENGINE_INVALID_REQUEST",
            GenerationEngineErrorKind::Io => "ENGINE_IO",
            GenerationEngineErrorKind::Protocol => "ENGINE_PROTOCOL",
            GenerationEngineErrorKind::Worker => "ENGINE_WORKER",
            GenerationEngineErrorKind::ProcessExit => "ENGINE_PROCESS_EXIT",
            GenerationEngineErrorKind::Cancelled => "JOB_CANCELLED",
            GenerationEngineErrorKind::Timeout => "ENGINE_TIMEOUT",
            GenerationEngineErrorKind::OutOfMemory => "ENGINE_OUT_OF_MEMORY",
            GenerationEngineErrorKind::InvalidOutput => "ENGINE_INVALID_OUTPUT",
            GenerationEngineErrorKind::ModelPackNotInstalled => "MODELPACK_NOT_INSTALLED",
            GenerationEngineErrorKind::ModelPackInvalid => "MODELPACK_INVALID",
            GenerationEngineErrorKind::ModelPackIncompatible => "MODELPACK_INCOMPATIBLE",
            GenerationEngineErrorKind::ModelPackIoError => "MODELPACK_IO_ERROR",
        }
    }
}

impl From<ModelRuntimeError> for GenerationEngineError {
    fn from(error: ModelRuntimeError) -> Self {
        let kind = match error.code {
            crate::ModelRuntimeErrorCode::ModelPackNotInstalled => {
                GenerationEngineErrorKind::ModelPackNotInstalled
            }
            crate::ModelRuntimeErrorCode::ModelPackInvalid => {
                GenerationEngineErrorKind::ModelPackInvalid
            }
            crate::ModelRuntimeErrorCode::ModelPackIncompatible => {
                GenerationEngineErrorKind::ModelPackIncompatible
            }
            crate::ModelRuntimeErrorCode::ModelPackIoError => {
                GenerationEngineErrorKind::ModelPackIoError
            }
        };
        Self::new(kind, error.to_string())
    }
}

impl Display for GenerationEngineError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for GenerationEngineError {}

#[derive(Debug, Clone, Default)]
pub struct GenerationCancelToken(Arc<AtomicBool>);

impl GenerationCancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub trait GenerationEnginePort: Send + Sync {
    /// Runs one generation request synchronously on the dispatcher thread.
    ///
    /// # Errors
    ///
    /// Returns a classified engine error for worker, protocol, resource, or output failures.
    fn run(
        &self,
        request: GenerationEngineRequest,
        progress: &mut dyn FnMut(EngineProgress),
        cancel_token: &GenerationCancelToken,
    ) -> Result<GenerationEngineResult, GenerationEngineError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenerationError {
    InvalidParams {
        field: &'static str,
        message: String,
    },
    InvalidOutputDirectory(String),
    DispatcherUnavailable(String),
    JobNotFound(JobId),
    RequestConflict(String),
    QueueUnavailable,
    ModelRuntime(ModelRuntimeError),
    ArtifactDelivery(ArtifactDeliveryError),
    Persistence(String),
}

impl GenerationError {
    pub(crate) fn invalid(field: &'static str, message: impl Into<String>) -> Self {
        Self::InvalidParams {
            field,
            message: message.into(),
        }
    }

    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::InvalidParams { .. } => "GENERATION_INVALID_PARAMS",
            Self::InvalidOutputDirectory(_) => "GENERATION_INVALID_OUTPUT_DIRECTORY",
            Self::DispatcherUnavailable(_) => "GENERATION_DISPATCHER_UNAVAILABLE",
            Self::JobNotFound(_) => "GENERATION_JOB_NOT_FOUND",
            Self::RequestConflict(_) => "GENERATION_REQUEST_CONFLICT",
            Self::QueueUnavailable => "GENERATION_QUEUE_UNAVAILABLE",
            Self::ModelRuntime(error) => error.stable_code(),
            Self::ArtifactDelivery(error) => error.stable_code(),
            Self::Persistence(_) => "GENERATION_PERSISTENCE",
        }
    }
}

impl Display for GenerationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidParams { field, message } => write!(formatter, "{field}: {message}"),
            Self::InvalidOutputDirectory(message) => formatter.write_str(message),
            Self::DispatcherUnavailable(message) => formatter.write_str(message),
            Self::JobNotFound(job_id) => write!(formatter, "generation job {job_id} was not found"),
            Self::RequestConflict(request_id) => write!(
                formatter,
                "generation request id is already bound to a different payload: {request_id}"
            ),
            Self::QueueUnavailable => formatter.write_str("generation queue is unavailable"),
            Self::ModelRuntime(error) => write!(formatter, "local ModelPack admission: {error}"),
            Self::ArtifactDelivery(error) => write!(formatter, "artifact delivery: {error}"),
            Self::Persistence(message) => write!(formatter, "generation persistence: {message}"),
        }
    }
}

impl std::error::Error for GenerationError {}

struct JobEntry {
    state: JobState,
    input: EngineGenerationInput,
    arrangement_pre_spawn: Option<MusicArrangementPreSpawnHandle>,
    sfx_production: Option<SfxProductionCandidateRecordV1>,
    cancel_token: GenerationCancelToken,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PersistedJobRecord {
    state: JobState,
    input: EngineGenerationInput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    arrangement_pre_spawn: Option<MusicArrangementPreSpawnHandle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sfx_production: Option<SfxProductionCandidateRecordV1>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PersistedGenerationLedger {
    jobs: BTreeMap<String, PersistedJobRecord>,
}

#[derive(Debug, Clone)]
pub(crate) struct SfxProductionReviewJobProjectionV1 {
    pub(crate) request_id: String,
    pub(crate) request_fingerprint_sha256: String,
    pub(crate) intent_id: String,
    pub(crate) intent_sha256: String,
    pub(crate) intent: crate::SfxProductionIntentV1,
    pub(crate) category: crate::SfxCategory,
    pub(crate) candidate_index: u8,
    pub(crate) candidate_count: u8,
    pub(crate) candidate_fingerprint_sha256: String,
    pub(crate) prompt_plan_sha256: String,
    pub(crate) capability_sha256: String,
    pub(crate) target_duration_ms: u32,
    pub(crate) loop_expected: bool,
    pub(crate) job_id: JobId,
    pub(crate) state: JobState,
}

struct QueuedGeneration {
    job_id: JobId,
    input: EngineGenerationInput,
    output_path: PathBuf,
    delivery: Option<crate::ArtifactDeliveryRequest>,
    arrangement_pre_spawn: Option<MusicArrangementPreSpawnHandle>,
    cancel_token: GenerationCancelToken,
}

/// Private durable link from a generation-ledger job to a strict arrangement submission.  This
/// is deliberately not part of `JobState`, IPC, MCP, or `MusicJobSubmission`: only the trusted
/// arrangement dispatcher may create it, and pre-spawn reloads the full record by this identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MusicArrangementPreSpawnHandle {
    submission_id: String,
    submission_fingerprint_sha256: String,
}

struct GenerationServiceInner {
    jobs: Mutex<HashMap<JobId, JobEntry>>,
    document: Mutex<ProjectDocument>,
    store: Arc<dyn ProjectDocumentStorePort>,
    sender: Sender<QueuedGeneration>,
    output_directory: PathBuf,
    admission: GenerationAdmission,
    artifact_delivery: Option<Arc<dyn ArtifactDeliveryPort>>,
    music_arrangement_pre_spawn: Option<Arc<dyn MusicArrangementPreSpawnAdmissionPort>>,
}

enum GenerationAdmission {
    ModelRuntime(Arc<dyn ModelRuntimePort>),
    /// Explicit compatibility seam for isolated tests that intentionally do not
    /// exercise local ModelPack admission. Production composition must never use it.
    TestBypass,
}

#[derive(Clone)]
pub struct GenerationService {
    inner: Arc<GenerationServiceInner>,
}

impl std::fmt::Debug for GenerationService {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GenerationService")
            .field("output_directory", &self.inner.output_directory)
            .finish_non_exhaustive()
    }
}

impl GenerationService {
    /// Creates a process-local registry and a single generation dispatcher.
    ///
    /// # Errors
    ///
    /// Returns an error unless `output_directory` is absolute.
    pub fn new(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: impl Into<PathBuf>,
        store: Arc<dyn ProjectDocumentStorePort>,
        model_runtime: Arc<dyn ModelRuntimePort>,
    ) -> Result<Self, GenerationError> {
        Self::build(
            engine,
            output_directory.into(),
            store,
            GenerationAdmission::ModelRuntime(model_runtime),
            None,
            None,
        )
    }

    /// Creates the production music dispatcher with a trusted pre-spawn arrangement authority.
    /// The authority is invoked only for durable arrangement submissions and re-loads their
    /// private record immediately before `GenerationEnginePort::run`.
    ///
    /// # Errors
    ///
    /// Returns the same storage and dispatcher setup errors as [`Self::new`].
    pub fn new_with_music_arrangement_pre_spawn(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: impl Into<PathBuf>,
        store: Arc<dyn ProjectDocumentStorePort>,
        model_runtime: Arc<dyn ModelRuntimePort>,
        music_arrangement_pre_spawn: Arc<dyn MusicArrangementPreSpawnAdmissionPort>,
    ) -> Result<Self, GenerationError> {
        Self::build(
            engine,
            output_directory.into(),
            store,
            GenerationAdmission::ModelRuntime(model_runtime),
            None,
            Some(music_arrangement_pre_spawn),
        )
    }

    /// Creates a generation service with a trusted controller artifact-delivery adapter.
    ///
    /// # Errors
    ///
    /// Returns a classified configuration, recovery, or dispatcher error.
    pub fn with_artifact_delivery(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: impl Into<PathBuf>,
        store: Arc<dyn ProjectDocumentStorePort>,
        model_runtime: Arc<dyn ModelRuntimePort>,
        artifact_delivery: Arc<dyn ArtifactDeliveryPort>,
    ) -> Result<Self, GenerationError> {
        Self::build(
            engine,
            output_directory.into(),
            store,
            GenerationAdmission::ModelRuntime(model_runtime),
            Some(artifact_delivery),
            None,
        )
    }

    /// Creates the production controller-delivery dispatcher with a trusted pre-spawn
    /// arrangement authority. Desktop/MCP composition must use this or the matching
    /// non-delivery constructor rather than an optional/test authority.
    ///
    /// # Errors
    ///
    /// Returns the same storage and dispatcher setup errors as [`Self::with_artifact_delivery`].
    pub fn with_artifact_delivery_and_music_arrangement_pre_spawn(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: impl Into<PathBuf>,
        store: Arc<dyn ProjectDocumentStorePort>,
        model_runtime: Arc<dyn ModelRuntimePort>,
        artifact_delivery: Arc<dyn ArtifactDeliveryPort>,
        music_arrangement_pre_spawn: Arc<dyn MusicArrangementPreSpawnAdmissionPort>,
    ) -> Result<Self, GenerationError> {
        Self::build(
            engine,
            output_directory.into(),
            store,
            GenerationAdmission::ModelRuntime(model_runtime),
            Some(artifact_delivery),
            Some(music_arrangement_pre_spawn),
        )
    }

    /// Creates a service for isolated application tests that explicitly bypasses
    /// ModelPack admission. Production composition must use [`Self::new`] or
    /// [`Self::with_artifact_delivery`] with the shared runtime inspector.
    ///
    /// # Errors
    ///
    /// Returns the same storage and dispatcher setup errors as production construction.
    pub fn new_for_tests_without_model_runtime_admission(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: impl Into<PathBuf>,
        store: Arc<dyn ProjectDocumentStorePort>,
    ) -> Result<Self, GenerationError> {
        Self::build(
            engine,
            output_directory.into(),
            store,
            GenerationAdmission::TestBypass,
            None,
            None,
        )
    }

    /// Creates an artifact-delivery test service with the same explicit
    /// ModelPack-admission bypass as [`Self::new_for_tests_without_model_runtime_admission`].
    /// Production composition must use [`Self::with_artifact_delivery`].
    ///
    /// # Errors
    ///
    /// Returns the same storage and dispatcher setup errors as production construction.
    pub fn with_artifact_delivery_for_tests_without_model_runtime_admission(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: impl Into<PathBuf>,
        store: Arc<dyn ProjectDocumentStorePort>,
        artifact_delivery: Arc<dyn ArtifactDeliveryPort>,
    ) -> Result<Self, GenerationError> {
        Self::build(
            engine,
            output_directory.into(),
            store,
            GenerationAdmission::TestBypass,
            Some(artifact_delivery),
            None,
        )
    }

    fn build(
        engine: Arc<dyn GenerationEnginePort>,
        output_directory: PathBuf,
        store: Arc<dyn ProjectDocumentStorePort>,
        admission: GenerationAdmission,
        artifact_delivery: Option<Arc<dyn ArtifactDeliveryPort>>,
        music_arrangement_pre_spawn: Option<Arc<dyn MusicArrangementPreSpawnAdmissionPort>>,
    ) -> Result<Self, GenerationError> {
        if !output_directory.is_absolute() {
            return Err(GenerationError::InvalidOutputDirectory(format!(
                "generation output directory must be absolute: {}",
                output_directory.display()
            )));
        }
        let document = store.load().map_err(persistence_error)?.into_document();
        let (jobs, recovered_interrupted_jobs) = restore_jobs(&document)?;
        let (sender, receiver) = mpsc::channel();
        let inner = Arc::new(GenerationServiceInner {
            jobs: Mutex::new(jobs),
            document: Mutex::new(document),
            store,
            sender,
            output_directory,
            admission,
            artifact_delivery,
            music_arrangement_pre_spawn,
        });
        if recovered_interrupted_jobs {
            let jobs = lock_jobs(&inner);
            checkpoint_locked(&inner, &jobs)?;
        }
        let weak_inner = Arc::downgrade(&inner);
        thread::Builder::new()
            .name("timbre-generation-dispatcher".to_owned())
            .spawn(move || dispatch_jobs(weak_inner, receiver, engine))
            .map_err(|error| {
                GenerationError::DispatcherUnavailable(format!(
                    "start generation dispatcher: {error}"
                ))
            })?;
        Ok(Self { inner })
    }

    /// Queues a music generation job using the fixed ACE-Step provider.
    ///
    /// # Errors
    ///
    /// Returns validation or queue availability errors.
    pub fn generate_music(&self, params: MusicGenerationParams) -> Result<JobId, GenerationError> {
        params.validate()?;
        self.admit(ModelRuntimeCapability::Music)?;
        self.enqueue(
            GenerationJobKind::Music,
            EngineGenerationInput::Music(params),
            None,
            None,
        )
    }

    /// Queues an idempotent controller-owned music generation job.
    ///
    /// # Errors
    ///
    /// Returns validation, request-conflict, persistence, delivery configuration,
    /// or queue availability errors.
    pub fn submit_music(&self, submission: MusicJobSubmission) -> Result<JobId, GenerationError> {
        submission.validate()?;
        let context = submission.context();
        let input = EngineGenerationInput::Music(submission.params);
        if let Some(job_id) = self.find_existing_submission(&context, &input)? {
            return Ok(job_id);
        }
        self.admit(ModelRuntimeCapability::Music)?;
        self.enqueue(GenerationJobKind::Music, input, Some(context), None)
    }

    /// Queues one persisted music-arrangement submission.  Unlike the general controller music
    /// method, this carries an internal-only durable handle that forces a fresh route/reference
    /// check before the engine may spawn a worker.  The caller cannot provide an assessment,
    /// path, component list, or `ready` flag.
    ///
    /// # Errors
    ///
    /// Returns an invalid-parameter or conflict error when the supplied opaque identity does not
    /// close with the already-validated orchestration submission.
    pub fn submit_arranged_music(
        &self,
        submission: MusicJobSubmission,
        submission_id: &str,
        submission_fingerprint_sha256: &str,
    ) -> Result<JobId, GenerationError> {
        submission.validate()?;
        if submission.request_id != submission_id
            || submission.payload_fingerprint.as_deref() != Some(submission_fingerprint_sha256)
            || !is_lower_sha256(submission_fingerprint_sha256)
            || !is_arrangement_submission_id(submission_id)
        {
            return Err(GenerationError::invalid(
                "arrangementSubmission",
                "does not close with the durable arrangement identity and fingerprint",
            ));
        }
        let context = submission.context();
        let input = EngineGenerationInput::Music(submission.params);
        let arrangement_pre_spawn = MusicArrangementPreSpawnHandle {
            submission_id: submission_id.to_owned(),
            submission_fingerprint_sha256: submission_fingerprint_sha256.to_owned(),
        };
        if let Some(job_id) =
            self.find_existing_arranged_submission(&context, &input, &arrangement_pre_spawn)?
        {
            return Ok(job_id);
        }
        self.admit(ModelRuntimeCapability::Music)?;
        self.enqueue(
            GenerationJobKind::Music,
            input,
            Some(context),
            Some(arrangement_pre_spawn),
        )
    }

    /// Requeues the same durable arrangement job only when its last terminal state was a
    /// pre-spawn admission failure. This is an internal recovery hook for the trusted
    /// arrangement dispatcher; it never creates a new logical job or accepts a caller-supplied
    /// route assessment, path, readiness flag, or worker identity.
    ///
    /// # Errors
    ///
    /// Returns a conflict when the opaque durable identity does not close with the existing
    /// ledger entry, or a normal ModelPack/queue/persistence error while requeuing it.
    pub fn retry_arranged_music(
        &self,
        submission: MusicJobSubmission,
        submission_id: &str,
        submission_fingerprint_sha256: &str,
    ) -> Result<Option<JobId>, GenerationError> {
        submission.validate()?;
        if submission.request_id != submission_id
            || submission.payload_fingerprint.as_deref() != Some(submission_fingerprint_sha256)
            || !is_lower_sha256(submission_fingerprint_sha256)
            || !is_arrangement_submission_id(submission_id)
        {
            return Err(GenerationError::invalid(
                "arrangementSubmission",
                "does not close with the durable arrangement identity and fingerprint",
            ));
        }
        let context = submission.context();
        let input = EngineGenerationInput::Music(submission.params);
        let arrangement_pre_spawn = MusicArrangementPreSpawnHandle {
            submission_id: submission_id.to_owned(),
            submission_fingerprint_sha256: submission_fingerprint_sha256.to_owned(),
        };

        let retryable = {
            let jobs = lock_jobs(&self.inner);
            let Some((_, entry)) = jobs.iter().find(|(_, entry)| {
                entry
                    .state
                    .context
                    .as_ref()
                    .is_some_and(|candidate| candidate.request_id == context.request_id)
            }) else {
                return Ok(None);
            };
            if entry.state.context.as_ref() != Some(&context)
                || entry.input != input
                || entry.arrangement_pre_spawn.as_ref() != Some(&arrangement_pre_spawn)
            {
                return Err(GenerationError::RequestConflict(context.request_id.clone()));
            }
            entry.state.status == JobStatus::Failed
                && entry.state.stage == ARRANGEMENT_PRE_SPAWN_FAILED_STAGE
        };
        if !retryable {
            return Ok(None);
        }
        // The coarse ModelPack gate is still checked for a retry, but the authoritative
        // request-scoped route/reference resolver runs again at pre-spawn below.
        self.admit(ModelRuntimeCapability::Music)?;

        let (job_id, queued, previous_state, previous_cancel_token) = {
            let mut jobs = lock_jobs(&self.inner);
            let Some(job_id) = jobs.iter().find_map(|(job_id, entry)| {
                entry
                    .state
                    .context
                    .as_ref()
                    .is_some_and(|candidate| candidate.request_id == context.request_id)
                    .then(|| job_id.clone())
            }) else {
                return Ok(None);
            };
            let cancel_token = GenerationCancelToken::default();
            let (previous_state, previous_cancel_token) = {
                let entry = jobs.get_mut(&job_id).expect("located job remains present");
                if entry.state.context.as_ref() != Some(&context)
                    || entry.input != input
                    || entry.arrangement_pre_spawn.as_ref() != Some(&arrangement_pre_spawn)
                {
                    return Err(GenerationError::RequestConflict(context.request_id.clone()));
                }
                if entry.state.status != JobStatus::Failed
                    || entry.state.stage != ARRANGEMENT_PRE_SPAWN_FAILED_STAGE
                {
                    return Ok(None);
                }
                let previous_state = entry.state.clone();
                let previous_cancel_token = entry.cancel_token.clone();
                entry.state.status = JobStatus::Queued;
                entry.state.progress = 0.0;
                entry.state.stage = "queued".to_owned();
                entry.state.result = None;
                entry.state.error = None;
                entry.cancel_token = cancel_token.clone();
                (previous_state, previous_cancel_token)
            };
            if let Err(error) = checkpoint_locked(&self.inner, &jobs) {
                let entry = jobs.get_mut(&job_id).expect("located job remains present");
                entry.state = previous_state;
                entry.cancel_token = previous_cancel_token;
                return Err(error);
            }
            let queued = QueuedGeneration {
                job_id: job_id.clone(),
                input: input.clone(),
                output_path: self.inner.output_directory.join(format!("{job_id}.wav")),
                delivery: context.delivery.clone(),
                arrangement_pre_spawn: Some(arrangement_pre_spawn.clone()),
                cancel_token,
            };
            (job_id, queued, previous_state, previous_cancel_token)
        };
        if self.inner.sender.send(queued).is_err() {
            let mut jobs = lock_jobs(&self.inner);
            if let Some(entry) = jobs.get_mut(&job_id)
                && entry.state.status == JobStatus::Queued
                && entry.arrangement_pre_spawn.as_ref() == Some(&arrangement_pre_spawn)
            {
                entry.state = previous_state;
                entry.cancel_token = previous_cancel_token;
                checkpoint_locked(&self.inner, &jobs)?;
            }
            return Err(GenerationError::QueueUnavailable);
        }
        Ok(Some(job_id))
    }

    /// Resolves an accepted controller request before an expensive or
    /// network-assisted request preparation step.
    ///
    /// # Errors
    ///
    /// Returns a request conflict when the identifier is already associated with
    /// different orchestration metadata.
    pub fn find_request(&self, context: &JobContext) -> Result<Option<JobId>, GenerationError> {
        context.validate()?;
        let jobs = lock_jobs(&self.inner);
        let Some((job_id, entry)) = jobs.iter().find(|(_, entry)| {
            entry
                .state
                .context
                .as_ref()
                .is_some_and(|candidate| candidate.request_id == context.request_id)
        }) else {
            return Ok(None);
        };
        if entry.state.context.as_ref() == Some(context) {
            return Ok(Some(job_id.clone()));
        }
        Err(GenerationError::RequestConflict(context.request_id.clone()))
    }

    /// Finds an already accepted model-independent SFX batch without consulting the provider
    /// planner. This is crate-private so public callers cannot use ledger internals as an
    /// alternative generation API.
    pub(crate) fn find_sfx_production_batch(
        &self,
        parent_request_id: &str,
        parent_request_fingerprint_sha256: &str,
    ) -> Result<Option<Vec<(u8, JobId)>>, GenerationError> {
        let jobs = lock_jobs(&self.inner);
        find_sfx_production_batch_locked(
            &jobs,
            parent_request_id,
            parent_request_fingerprint_sha256,
        )
    }

    pub(crate) fn project_sfx_production_review_batch(
        &self,
        parent_request_id: &str,
    ) -> Result<Option<Vec<SfxProductionReviewJobProjectionV1>>, GenerationError> {
        let jobs = lock_jobs(&self.inner);
        let Some((parent_fingerprint, _)) = jobs.values().find_map(|entry| {
            entry.sfx_production.as_ref().and_then(|record| {
                (record.parent_request_id() == parent_request_id).then(|| {
                    (
                        record.parent_request_fingerprint_sha256().to_owned(),
                        record.candidate_count(),
                    )
                })
            })
        }) else {
            return Ok(None);
        };
        let ordered = find_sfx_production_batch_locked(
            &jobs,
            parent_request_id,
            &parent_fingerprint,
        )?
        .ok_or_else(|| {
            GenerationError::Persistence(format!(
                "SFX production batch {parent_request_id} disappeared during review projection"
            ))
        })?;
        let mut projections = Vec::with_capacity(ordered.len());
        for (_, job_id) in ordered {
            let entry = jobs.get(&job_id).ok_or_else(|| {
                GenerationError::Persistence(format!(
                    "SFX production review job {job_id} disappeared"
                ))
            })?;
            let record = entry.sfx_production.as_ref().ok_or_else(|| {
                GenerationError::Persistence(format!(
                    "SFX production review job {job_id} lost candidate metadata"
                ))
            })?;
            projections.push(SfxProductionReviewJobProjectionV1 {
                request_id: record.parent_request_id().to_owned(),
                request_fingerprint_sha256: record.parent_request_fingerprint_sha256().to_owned(),
                intent_id: record.intent_id().to_owned(),
                intent_sha256: record.intent_sha256().to_owned(),
                intent: record.intent().clone(),
                category: record.category(),
                candidate_index: record.candidate_index(),
                candidate_count: record.candidate_count(),
                candidate_fingerprint_sha256: record
                    .candidate_fingerprint_sha256()
                    .map_err(sfx_production_persistence_error)?,
                prompt_plan_sha256: record.prompt_plan_sha256().to_owned(),
                capability_sha256: record.capability_sha256().to_owned(),
                target_duration_ms: record.target_duration_ms(),
                loop_expected: record.loop_expected(),
                job_id: job_id.clone(),
                state: entry.state.clone(),
            });
        }
        Ok(Some(projections))
    }

    /// Atomically checkpoints every candidate in one validated SFX production batch before the
    /// first dispatcher send. Provider planning and category admission happen in
    /// `SfxProductionEntryService`; this method retains the existing ModelPack gate and the
    /// authoritative `timbre.generation` ledger.
    pub(crate) fn submit_sfx_production_batch(
        &self,
        candidates: Vec<SfxProductionCandidateRecordV1>,
    ) -> Result<SfxProductionLedgerBatchOutcome, GenerationError> {
        let (parent_request_id, parent_fingerprint, candidate_count) =
            validate_sfx_production_records(&candidates)?;
        if let Some(existing) =
            self.find_sfx_production_batch(&parent_request_id, &parent_fingerprint)?
        {
            return Ok(SfxProductionLedgerBatchOutcome {
                candidates: existing,
                idempotent_replay: true,
            });
        }

        // This is the same coarse local ModelPack admission used by the legacy path. The
        // infrastructure engine resolves and re-inspects the pack again immediately before the
        // worker is launched.
        self.admit(ModelRuntimeCapability::SoundEffects)?;

        let mut jobs = lock_jobs(&self.inner);
        if let Some(existing) =
            find_sfx_production_batch_locked(&jobs, &parent_request_id, &parent_fingerprint)?
        {
            return Ok(SfxProductionLedgerBatchOutcome {
                candidates: existing,
                idempotent_replay: true,
            });
        }

        let mut inserted_job_ids = Vec::with_capacity(usize::from(candidate_count));
        let mut queued = Vec::with_capacity(usize::from(candidate_count));
        for record in candidates {
            let params = record.project_generation_params();
            params.validate()?;
            record
                .validate_projection(&params)
                .map_err(sfx_production_persistence_error)?;
            let input = EngineGenerationInput::Sfx(params);
            let context = sfx_production_context(&record)?;
            if jobs.values().any(|entry| {
                entry
                    .state
                    .context
                    .as_ref()
                    .is_some_and(|candidate| candidate.request_id == context.request_id)
            }) {
                for inserted in &inserted_job_ids {
                    jobs.remove(inserted);
                }
                return Err(GenerationError::RequestConflict(context.request_id));
            }
            let job_id = JobId::next();
            let output_path = self.inner.output_directory.join(format!("{job_id}.wav"));
            let cancel_token = GenerationCancelToken::default();
            let state = JobState {
                job_id: job_id.clone(),
                context: Some(context),
                kind: GenerationJobKind::Sfx,
                status: JobStatus::Queued,
                progress: 0.0,
                stage: "queued".to_owned(),
                result: None,
                error: None,
            };
            jobs.insert(
                job_id.clone(),
                JobEntry {
                    state,
                    input: input.clone(),
                    arrangement_pre_spawn: None,
                    sfx_production: Some(record),
                    cancel_token: cancel_token.clone(),
                },
            );
            inserted_job_ids.push(job_id.clone());
            queued.push(QueuedGeneration {
                job_id,
                input,
                output_path,
                delivery: None,
                arrangement_pre_spawn: None,
                cancel_token,
            });
        }

        if let Err(error) = checkpoint_locked(&self.inner, &jobs) {
            for job_id in &inserted_job_ids {
                jobs.remove(job_id);
            }
            return Err(error);
        }
        let receipt =
            find_sfx_production_batch_locked(&jobs, &parent_request_id, &parent_fingerprint)?
                .ok_or_else(|| {
                    GenerationError::Persistence(
                        "checkpointed SFX production batch disappeared from the in-memory ledger"
                            .to_owned(),
                    )
                })?;
        drop(jobs);

        for queued_generation in queued {
            if self.inner.sender.send(queued_generation).is_err() {
                let mut jobs = lock_jobs(&self.inner);
                for job_id in &inserted_job_ids {
                    if let Some(entry) = jobs.get_mut(job_id)
                        && entry.state.status == JobStatus::Queued
                    {
                        fail_entry(
                            entry,
                            "GENERATION_QUEUE_UNAVAILABLE",
                            "generation dispatcher is unavailable after the durable batch checkpoint",
                        );
                    }
                }
                checkpoint_locked(&self.inner, &jobs)?;
                return Err(GenerationError::QueueUnavailable);
            }
        }
        Ok(SfxProductionLedgerBatchOutcome {
            candidates: receipt,
            idempotent_replay: false,
        })
    }

    /// Queues a sound-effect generation job using the selected verified local provider.
    ///
    /// # Errors
    ///
    /// Returns validation or queue availability errors.
    pub fn generate_sfx(&self, params: SfxGenerationParams) -> Result<JobId, GenerationError> {
        params.validate()?;
        self.admit(ModelRuntimeCapability::SoundEffects)?;
        self.enqueue(
            GenerationJobKind::Sfx,
            EngineGenerationInput::Sfx(params),
            None,
            None,
        )
    }

    fn enqueue(
        &self,
        kind: GenerationJobKind,
        input: EngineGenerationInput,
        context: Option<JobContext>,
        arrangement_pre_spawn: Option<MusicArrangementPreSpawnHandle>,
    ) -> Result<JobId, GenerationError> {
        let mut jobs = lock_jobs(&self.inner);
        if let Some(context) = &context {
            context.validate()?;
            if let Some((job_id, entry)) = jobs.iter().find(|(_, entry)| {
                entry
                    .state
                    .context
                    .as_ref()
                    .is_some_and(|candidate| candidate.request_id == context.request_id)
            }) {
                if entry.state.context.as_ref() == Some(context)
                    && entry.input == input
                    && entry.arrangement_pre_spawn == arrangement_pre_spawn
                {
                    return Ok(job_id.clone());
                }
                return Err(GenerationError::RequestConflict(context.request_id.clone()));
            }
        }
        let job_id = JobId::next();
        let output_path = self.inner.output_directory.join(format!("{job_id}.wav"));
        let cancel_token = GenerationCancelToken::default();
        let state = JobState {
            job_id: job_id.clone(),
            context: context.clone(),
            kind,
            status: JobStatus::Queued,
            progress: 0.0,
            stage: "queued".to_owned(),
            result: None,
            error: None,
        };
        jobs.insert(
            job_id.clone(),
            JobEntry {
                state,
                input: input.clone(),
                arrangement_pre_spawn: arrangement_pre_spawn.clone(),
                sfx_production: None,
                cancel_token: cancel_token.clone(),
            },
        );
        if let Err(error) = checkpoint_locked(&self.inner, &jobs) {
            jobs.remove(&job_id);
            return Err(error);
        }
        drop(jobs);
        if self
            .inner
            .sender
            .send(QueuedGeneration {
                job_id: job_id.clone(),
                input,
                output_path,
                delivery: context.and_then(|context| context.delivery),
                arrangement_pre_spawn,
                cancel_token,
            })
            .is_err()
        {
            let mut jobs = lock_jobs(&self.inner);
            jobs.remove(&job_id);
            checkpoint_locked(&self.inner, &jobs)?;
            return Err(GenerationError::QueueUnavailable);
        }
        Ok(job_id)
    }

    fn admit(&self, capability: ModelRuntimeCapability) -> Result<(), GenerationError> {
        match &self.inner.admission {
            GenerationAdmission::ModelRuntime(runtime) => runtime
                .admit_capability(capability)
                .map_err(GenerationError::ModelRuntime),
            GenerationAdmission::TestBypass => Ok(()),
        }
    }

    fn find_existing_submission(
        &self,
        context: &JobContext,
        input: &EngineGenerationInput,
    ) -> Result<Option<JobId>, GenerationError> {
        let jobs = lock_jobs(&self.inner);
        let Some((job_id, entry)) = jobs.iter().find(|(_, entry)| {
            entry
                .state
                .context
                .as_ref()
                .is_some_and(|candidate| candidate.request_id == context.request_id)
        }) else {
            return Ok(None);
        };
        if entry.state.context.as_ref() == Some(context) && entry.input == *input {
            return Ok(Some(job_id.clone()));
        }
        Err(GenerationError::RequestConflict(context.request_id.clone()))
    }

    fn find_existing_arranged_submission(
        &self,
        context: &JobContext,
        input: &EngineGenerationInput,
        arrangement_pre_spawn: &MusicArrangementPreSpawnHandle,
    ) -> Result<Option<JobId>, GenerationError> {
        let jobs = lock_jobs(&self.inner);
        let Some((job_id, entry)) = jobs.iter().find(|(_, entry)| {
            entry
                .state
                .context
                .as_ref()
                .is_some_and(|candidate| candidate.request_id == context.request_id)
        }) else {
            return Ok(None);
        };
        if entry.state.context.as_ref() == Some(context)
            && entry.input == *input
            && entry.arrangement_pre_spawn.as_ref() == Some(arrangement_pre_spawn)
        {
            return Ok(Some(job_id.clone()));
        }
        Err(GenerationError::RequestConflict(context.request_id.clone()))
    }

    /// Returns a snapshot of a queued, running, or terminal job.
    ///
    /// # Errors
    ///
    /// Returns `JobNotFound` for unknown identifiers.
    pub fn get_job(&self, job_id: &JobId) -> Result<JobState, GenerationError> {
        lock_jobs(&self.inner)
            .get(job_id)
            .map(|entry| entry.state.clone())
            .ok_or_else(|| GenerationError::JobNotFound(job_id.clone()))
    }

    /// Returns every generation job restored from or checkpointed to the project document.
    #[must_use]
    pub fn list_jobs(&self) -> Vec<JobState> {
        let mut jobs = lock_jobs(&self.inner)
            .values()
            .map(|entry| entry.state.clone())
            .collect::<Vec<_>>();
        jobs.sort_by(|left, right| right.job_id.as_str().cmp(left.job_id.as_str()));
        jobs
    }

    /// Returns a read-only projection of the authoritative project document.
    #[must_use]
    pub fn get_project_overview(&self) -> ProjectOverview {
        let recent_job = self.list_jobs().into_iter().next();
        let document = self
            .inner
            .document
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let generated_assets = document
            .assets()
            .values()
            .filter(|asset| asset.kind() == ProjectAssetKind::Generated)
            .map(|asset| ProjectAssetOverview {
                asset_id: asset.asset_id().clone(),
            })
            .collect();
        ProjectOverview {
            project_id: document.project_id().as_str().to_owned(),
            display_name: document.display_name().to_owned(),
            revision: document.revision().get(),
            generated_assets,
            recent_job,
        }
    }

    /// Requests cancellation. The operation is idempotent for terminal jobs.
    ///
    /// # Errors
    ///
    /// Returns `JobNotFound` for unknown identifiers.
    pub fn cancel_job(&self, job_id: &JobId) -> Result<JobState, GenerationError> {
        let mut jobs = lock_jobs(&self.inner);
        let previous = {
            let entry = jobs
                .get_mut(job_id)
                .ok_or_else(|| GenerationError::JobNotFound(job_id.clone()))?;
            if entry.state.status.is_terminal() {
                return Ok(entry.state.clone());
            }
            let previous = entry.state.clone();
            entry.state.status = JobStatus::Cancelled;
            entry.state.stage = "cancelled".to_owned();
            entry.state.error = None;
            previous
        };
        if let Err(error) = checkpoint_locked(&self.inner, &jobs) {
            jobs.get_mut(job_id).expect("job remains present").state = previous;
            return Err(error);
        }
        let entry = jobs.get(job_id).expect("job remains present");
        entry.cancel_token.cancel();
        Ok(entry.state.clone())
    }
}

impl SystemInteractionProjectAssetRegistrarPort for GenerationService {
    fn register_generated_asset(
        &self,
        asset: ProjectAsset,
        saved_at: &str,
    ) -> Result<SystemInteractionProjectAssetRegistration, SystemInteractionAssetPersistenceError>
    {
        let mut current = self.inner.store.load().map_err(|error| {
            SystemInteractionAssetPersistenceError::new(format!(
                "load ProjectDocument before asset registration: {error}"
            ))
        })?;
        for _ in 0..PROJECT_DOCUMENT_CAS_RETRY_LIMIT {
            if let Some(existing) = current.assets().get(asset.asset_id()) {
                if existing != &asset {
                    return Err(SystemInteractionAssetPersistenceError::new(format!(
                        "asset identity {} is already bound to different media",
                        asset.asset_id()
                    )));
                }
                let project_revision = current.revision().get();
                *self
                    .inner
                    .document
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = current.into_document();
                return Ok(SystemInteractionProjectAssetRegistration {
                    created: false,
                    project_revision,
                });
            }
            let expected_revision = current.revision();
            let mut next = current.document().clone();
            next.upsert_asset(asset.clone(), saved_at.to_owned())
                .map_err(|error| {
                    SystemInteractionAssetPersistenceError::new(format!(
                        "add generated asset to ProjectDocument: {error}"
                    ))
                })?;
            let next = ValidatedProjectDocument::new(next).map_err(|error| {
                SystemInteractionAssetPersistenceError::new(format!(
                    "validate ProjectDocument after asset registration: {error}"
                ))
            })?;
            match self
                .inner
                .store
                .compare_and_swap(expected_revision, &next)
                .map_err(|error| {
                    SystemInteractionAssetPersistenceError::new(format!(
                        "commit generated asset to ProjectDocument: {error}"
                    ))
                })? {
                ProjectDocumentStoreCasOutcome::Applied { document } => {
                    let project_revision = document.revision().get();
                    *self
                        .inner
                        .document
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        document.into_document();
                    return Ok(SystemInteractionProjectAssetRegistration {
                        created: true,
                        project_revision,
                    });
                }
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(SystemInteractionAssetPersistenceError::new(format!(
            "ProjectDocument asset registration conflicted after {PROJECT_DOCUMENT_CAS_RETRY_LIMIT} attempts"
        )))
    }
}

impl SystemInteractionReviewedCandidateAssetRegistrarPort for GenerationService {
    fn register_reviewed_candidate_asset(
        &self,
        asset: ProjectAsset,
        lineage: SystemInteractionReviewedCandidateAssetLineageV1,
        saved_at: &str,
    ) -> Result<SystemInteractionProjectAssetRegistration, SystemInteractionAssetPersistenceError>
    {
        let mut current = self.inner.store.load().map_err(|error| {
            SystemInteractionAssetPersistenceError::new(format!(
                "load ProjectDocument before reviewed asset registration: {error}"
            ))
        })?;
        for _ in 0..PROJECT_DOCUMENT_CAS_RETRY_LIMIT {
            let expected_revision = current.revision();
            let mut next = current.document().clone();
            let created = crate::upsert_system_interaction_reviewed_candidate_asset(
                &mut next,
                asset.clone(),
                lineage.clone(),
                saved_at,
            )?;
            if &next == current.document() {
                return Ok(SystemInteractionProjectAssetRegistration {
                    created: false,
                    project_revision: current.revision().get(),
                });
            }
            let next = ValidatedProjectDocument::new(next).map_err(|error| {
                SystemInteractionAssetPersistenceError::new(format!(
                    "validate ProjectDocument after reviewed asset registration: {error}"
                ))
            })?;
            match self
                .inner
                .store
                .compare_and_swap(expected_revision, &next)
                .map_err(|error| {
                    SystemInteractionAssetPersistenceError::new(format!(
                        "commit reviewed asset and lineage: {error}"
                    ))
                })? {
                ProjectDocumentStoreCasOutcome::Applied { document } => {
                    let project_revision = document.revision().get();
                    *self
                        .inner
                        .document
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) =
                        document.into_document();
                    return Ok(SystemInteractionProjectAssetRegistration {
                        created,
                        project_revision,
                    });
                }
                ProjectDocumentStoreCasOutcome::Conflict { current: latest } => current = latest,
            }
        }
        Err(SystemInteractionAssetPersistenceError::new(format!(
            "ProjectDocument reviewed asset registration conflicted after {PROJECT_DOCUMENT_CAS_RETRY_LIMIT} attempts"
        )))
    }
}

pub trait GenerateMusic {
    fn generate_music(&self, params: MusicGenerationParams) -> Result<JobId, GenerationError>;
}

impl GenerateMusic for GenerationService {
    fn generate_music(&self, params: MusicGenerationParams) -> Result<JobId, GenerationError> {
        Self::generate_music(self, params)
    }
}

pub trait GenerateSfx {
    fn generate_sfx(&self, params: SfxGenerationParams) -> Result<JobId, GenerationError>;
}

impl GenerateSfx for GenerationService {
    fn generate_sfx(&self, params: SfxGenerationParams) -> Result<JobId, GenerationError> {
        Self::generate_sfx(self, params)
    }
}

pub trait GetGenerationJob {
    fn get_job(&self, job_id: &JobId) -> Result<JobState, GenerationError>;
}

pub trait ListGenerationJobs {
    fn list_jobs(&self) -> Vec<JobState>;
}

impl ListGenerationJobs for GenerationService {
    fn list_jobs(&self) -> Vec<JobState> {
        Self::list_jobs(self)
    }
}

pub trait GetProjectOverview {
    fn get_project_overview(&self) -> ProjectOverview;
}

impl GetProjectOverview for GenerationService {
    fn get_project_overview(&self) -> ProjectOverview {
        Self::get_project_overview(self)
    }
}

impl GetGenerationJob for GenerationService {
    fn get_job(&self, job_id: &JobId) -> Result<JobState, GenerationError> {
        Self::get_job(self, job_id)
    }
}

pub trait CancelGeneration {
    fn cancel_job(&self, job_id: &JobId) -> Result<JobState, GenerationError>;
}

impl CancelGeneration for GenerationService {
    fn cancel_job(&self, job_id: &JobId) -> Result<JobState, GenerationError> {
        Self::cancel_job(self, job_id)
    }
}

fn validate_sfx_production_records(
    records: &[SfxProductionCandidateRecordV1],
) -> Result<(String, String, u8), GenerationError> {
    let Some(first) = records.first() else {
        return Err(GenerationError::invalid(
            "sfxProduction.candidates",
            "must contain a bounded candidate batch",
        ));
    };
    first.validate().map_err(sfx_production_persistence_error)?;
    let parent_request_id = first.parent_request_id().to_owned();
    let parent_fingerprint = first.parent_request_fingerprint_sha256().to_owned();
    let candidate_count = first.candidate_count();
    if records.len() != usize::from(candidate_count) {
        return Err(GenerationError::invalid(
            "sfxProduction.candidateCount",
            "candidate records do not fill the declared bounded batch",
        ));
    }
    let mut indices = std::collections::HashSet::with_capacity(records.len());
    for record in records {
        record
            .validate()
            .map_err(sfx_production_persistence_error)?;
        if record.parent_request_id() != parent_request_id
            || record.parent_request_fingerprint_sha256() != parent_fingerprint
            || record.candidate_count() != candidate_count
            || !indices.insert(record.candidate_index())
        {
            return Err(GenerationError::invalid(
                "sfxProduction.candidates",
                "candidate records do not form one exact parent batch",
            ));
        }
    }
    if !(1..=candidate_count).all(|index| indices.contains(&index)) {
        return Err(GenerationError::invalid(
            "sfxProduction.candidateIndex",
            "candidate indices must be the complete one-based batch range",
        ));
    }
    Ok((parent_request_id, parent_fingerprint, candidate_count))
}

fn find_sfx_production_batch_locked(
    jobs: &HashMap<JobId, JobEntry>,
    parent_request_id: &str,
    parent_request_fingerprint_sha256: &str,
) -> Result<Option<Vec<(u8, JobId)>>, GenerationError> {
    let mut matches = jobs
        .iter()
        .filter_map(|(job_id, entry)| {
            entry
                .sfx_production
                .as_ref()
                .filter(|record| record.parent_request_id() == parent_request_id)
                .map(|record| (job_id, entry, record))
        })
        .collect::<Vec<_>>();
    if matches.is_empty() {
        return Ok(None);
    }
    if matches.iter().any(|(_, _, record)| {
        record.parent_request_fingerprint_sha256() != parent_request_fingerprint_sha256
    }) {
        return Err(GenerationError::RequestConflict(
            parent_request_id.to_owned(),
        ));
    }
    let expected_count = matches[0].2.candidate_count();
    if matches.len() != usize::from(expected_count) {
        return Err(GenerationError::Persistence(format!(
            "SFX production batch {parent_request_id} is incomplete"
        )));
    }
    let mut indices = std::collections::HashSet::with_capacity(matches.len());
    for (_, entry, record) in &matches {
        record
            .validate()
            .map_err(sfx_production_persistence_error)?;
        let EngineGenerationInput::Sfx(params) = &entry.input else {
            return Err(GenerationError::Persistence(format!(
                "SFX production batch {parent_request_id} contains a non-SFX engine input"
            )));
        };
        record
            .validate_projection(params)
            .map_err(sfx_production_persistence_error)?;
        if entry.arrangement_pre_spawn.is_some()
            || entry.state.kind != GenerationJobKind::Sfx
            || entry.state.context.as_ref() != Some(&sfx_production_context(record)?)
            || record.candidate_count() != expected_count
            || !indices.insert(record.candidate_index())
        {
            return Err(GenerationError::Persistence(format!(
                "SFX production batch {parent_request_id} has inconsistent durable metadata"
            )));
        }
    }
    if !(1..=expected_count).all(|index| indices.contains(&index)) {
        return Err(GenerationError::Persistence(format!(
            "SFX production batch {parent_request_id} has incomplete candidate indices"
        )));
    }
    matches.sort_by_key(|(_, _, record)| record.candidate_index());
    Ok(Some(
        matches
            .into_iter()
            .map(|(job_id, _, record)| (record.candidate_index(), job_id.clone()))
            .collect(),
    ))
}

fn sfx_production_context(
    record: &SfxProductionCandidateRecordV1,
) -> Result<JobContext, GenerationError> {
    let context = JobContext {
        request_id: record
            .candidate_request_id()
            .map_err(sfx_production_persistence_error)?,
        payload_fingerprint: Some(
            record
                .candidate_fingerprint_sha256()
                .map_err(sfx_production_persistence_error)?,
        ),
        workflow_id: record.workflow_id(),
        delivery: None,
    };
    context.validate()?;
    Ok(context)
}

fn sfx_production_persistence_error(error: crate::SfxProductionEntryError) -> GenerationError {
    GenerationError::Persistence(format!(
        "validate durable SFX production candidate: {error}"
    ))
}

fn dispatch_jobs(
    weak_inner: Weak<GenerationServiceInner>,
    receiver: Receiver<QueuedGeneration>,
    engine: Arc<dyn GenerationEnginePort>,
) {
    while let Ok(queued) = receiver.recv() {
        let Some(inner) = weak_inner.upgrade() else {
            return;
        };
        if queued.cancel_token.is_cancelled() {
            continue;
        }
        if let Some(handle) = queued.arrangement_pre_spawn.as_ref() {
            let pre_spawn = inner
                .music_arrangement_pre_spawn
                .as_ref()
                .ok_or_else(|| {
                    MusicArrangementPreSpawnAdmissionFailure::new(
                        "ARRANGEMENT_ROUTE_UNAVAILABLE",
                        "the local pre-spawn arrangement authority is unavailable",
                    )
                })
                .and_then(|authority| {
                    authority.revalidate_before_worker_start(
                        &handle.submission_id,
                        &handle.submission_fingerprint_sha256,
                    )
                });
            if let Err(failure) = pre_spawn {
                let mut jobs = lock_jobs(&inner);
                let Some(entry) = jobs.get_mut(&queued.job_id) else {
                    continue;
                };
                if entry.state.status != JobStatus::Queued {
                    continue;
                }
                fail_pre_spawn_entry(entry, failure.code(), failure.guidance());
                if let Err(error) = checkpoint_locked(&inner, &jobs) {
                    let entry = jobs.get_mut(&queued.job_id).expect("job remains present");
                    fail_entry(entry, error.stable_code(), error.to_string());
                    let _ = checkpoint_locked(&inner, &jobs);
                }
                continue;
            }
        }
        {
            let mut jobs = lock_jobs(&inner);
            let Some(entry) = jobs.get_mut(&queued.job_id) else {
                continue;
            };
            if entry.state.status != JobStatus::Queued {
                continue;
            }
            entry.state.status = JobStatus::Running;
            entry.state.stage = "starting".to_owned();
            if let Err(error) = checkpoint_locked(&inner, &jobs) {
                let entry = jobs.get_mut(&queued.job_id).expect("job remains present");
                fail_entry(entry, error.stable_code(), error.to_string());
                let _ = checkpoint_locked(&inner, &jobs);
                continue;
            }
        }

        let progress_inner = Arc::clone(&inner);
        let progress_job_id = queued.job_id.clone();
        let result = engine
            .run(
                GenerationEngineRequest {
                    job_id: queued.job_id.clone(),
                    output_path: queued.output_path,
                    input: queued.input,
                },
                &mut |progress| update_progress(&progress_inner, &progress_job_id, progress),
                &queued.cancel_token,
            )
            .map_err(DispatchFailure::Engine);
        let result = result.and_then(|result| {
            deliver_generated_artifact(&inner, queued.delivery.as_ref(), &result)
                .map(|delivered_artifact| (result, delivered_artifact))
                .map_err(DispatchFailure::Delivery)
        });
        let mut jobs = lock_jobs(&inner);
        let Some(entry) = jobs.get_mut(&queued.job_id) else {
            continue;
        };
        if entry.state.status != JobStatus::Running {
            continue;
        }
        match result {
            Ok((result, delivered_artifact)) => {
                succeed_entry(entry, result, delivered_artifact);
            }
            Err(DispatchFailure::Engine(error))
                if error.kind == GenerationEngineErrorKind::Cancelled
                    || queued.cancel_token.is_cancelled() =>
            {
                entry.state.status = JobStatus::Cancelled;
                entry.state.stage = "cancelled".to_owned();
                entry.state.error = None;
            }
            Err(DispatchFailure::Engine(error)) => {
                fail_entry(entry, error.stable_code(), error.message);
            }
            Err(DispatchFailure::Delivery(error)) => {
                fail_entry(entry, error.stable_code(), error.to_string());
            }
        }
        if let Err(error) = checkpoint_locked(&inner, &jobs) {
            let entry = jobs.get_mut(&queued.job_id).expect("job remains present");
            fail_entry(entry, error.stable_code(), error.to_string());
            let _ = checkpoint_locked(&inner, &jobs);
        }
    }
}

enum DispatchFailure {
    Engine(GenerationEngineError),
    Delivery(ArtifactDeliveryError),
}

fn deliver_generated_artifact(
    inner: &GenerationServiceInner,
    request: Option<&crate::ArtifactDeliveryRequest>,
    result: &GenerationEngineResult,
) -> Result<Option<DeliveredArtifact>, ArtifactDeliveryError> {
    let Some(request) = request else {
        return Ok(None);
    };
    let delivery = inner.artifact_delivery.as_ref().ok_or_else(|| {
        ArtifactDeliveryError::InvalidRequest(
            "controller artifact delivery is not configured for this Timbre process".to_owned(),
        )
    })?;
    delivery
        .deliver(&result.wav_path, request, result.bytes, &result.sha256)
        .map(Some)
}

fn lock_jobs(
    inner: &GenerationServiceInner,
) -> std::sync::MutexGuard<'_, HashMap<JobId, JobEntry>> {
    inner
        .jobs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn update_progress(inner: &GenerationServiceInner, job_id: &JobId, progress: EngineProgress) {
    let mut jobs = lock_jobs(inner);
    let changed = if let Some(entry) = jobs.get_mut(job_id)
        && entry.state.status == JobStatus::Running
    {
        let fraction = if progress.fraction.is_finite() {
            progress.fraction.clamp(0.0, 1.0)
        } else {
            entry.state.progress
        };
        entry.state.progress = entry.state.progress.max(fraction);
        if !progress.stage.trim().is_empty() {
            entry.state.stage = progress.stage;
        }
        true
    } else {
        false
    };
    if changed && let Err(error) = checkpoint_locked(inner, &jobs) {
        let entry = jobs.get_mut(job_id).expect("job remains present");
        entry.cancel_token.cancel();
        fail_entry(entry, error.stable_code(), error.to_string());
        let _ = checkpoint_locked(inner, &jobs);
    }
}

fn succeed_entry(
    entry: &mut JobEntry,
    result: GenerationEngineResult,
    delivered_artifact: Option<DeliveredArtifact>,
) {
    entry.state.status = JobStatus::Succeeded;
    entry.state.progress = 1.0;
    entry.state.stage = "complete".to_owned();
    entry.state.result = Some(JobResult {
        wav_path: result.wav_path,
        delivered_artifact,
        sample_rate_hz: result.sample_rate_hz,
        channels: result.channels,
        sample_width_bits: result.sample_width_bits,
        frames: result.frames,
        bytes: result.bytes,
        sha256: result.sha256,
        engine: result.engine,
        elapsed_seconds: result.elapsed_seconds,
        generation_seconds: result.generation_seconds,
        gpu_peak_allocated_bytes: result.gpu_peak_allocated_bytes,
        gpu_peak_reserved_bytes: result.gpu_peak_reserved_bytes,
        gpu_name: result.gpu_name,
        runtime_revision: result.runtime_revision,
        model_revision: result.model_revision,
        mastering: result.mastering,
    });
    entry.state.error = None;
}

fn fail_entry(entry: &mut JobEntry, code: impl Into<String>, message: impl Into<String>) {
    entry.state.status = JobStatus::Failed;
    entry.state.stage = "failed".to_owned();
    entry.state.result = None;
    entry.state.error = Some(JobError {
        code: code.into(),
        message: message.into(),
    });
}

fn fail_pre_spawn_entry(entry: &mut JobEntry, code: impl Into<String>, message: impl Into<String>) {
    entry.state.status = JobStatus::Failed;
    entry.state.stage = ARRANGEMENT_PRE_SPAWN_FAILED_STAGE.to_owned();
    entry.state.result = None;
    entry.state.error = Some(JobError {
        code: code.into(),
        message: message.into(),
    });
}

fn restore_jobs(
    document: &ProjectDocument,
) -> Result<(HashMap<JobId, JobEntry>, bool), GenerationError> {
    let Some(value) = document.extensions().get(GENERATION_EXTENSION_KEY) else {
        return Ok((HashMap::new(), false));
    };
    let ledger: PersistedGenerationLedger =
        serde_json::from_value(serde_json::to_value(value).map_err(|error| {
            GenerationError::Persistence(format!(
                "encode {GENERATION_EXTENSION_KEY} domain value: {error}"
            ))
        })?)
        .map_err(|error| {
            GenerationError::Persistence(format!(
                "decode {GENERATION_EXTENSION_KEY} extension: {error}"
            ))
        })?;
    let mut jobs = HashMap::with_capacity(ledger.jobs.len());
    let mut recovered_interrupted_jobs = false;
    for (key, record) in ledger.jobs {
        let job_id = JobId::parse(key.clone()).map_err(|error| {
            GenerationError::Persistence(format!("invalid persisted job key {key}: {error}"))
        })?;
        if record.state.job_id != job_id {
            return Err(GenerationError::Persistence(format!(
                "persisted job key {key} does not match state job id {}",
                record.state.job_id
            )));
        }
        match (&record.input, &record.sfx_production) {
            (EngineGenerationInput::Music(params), None) => params.validate()?,
            (EngineGenerationInput::Music(_), Some(_)) => {
                return Err(GenerationError::Persistence(format!(
                    "persisted job {key} attaches SFX production metadata to a music input"
                )));
            }
            (EngineGenerationInput::Sfx(params), None) => params.validate()?,
            (EngineGenerationInput::Sfx(params), Some(production)) => {
                params.validate()?;
                production
                    .validate_projection(params)
                    .map_err(sfx_production_persistence_error)?;
                if record.arrangement_pre_spawn.is_some()
                    || record.state.kind != GenerationJobKind::Sfx
                    || record.state.context.as_ref() != Some(&sfx_production_context(production)?)
                {
                    return Err(GenerationError::Persistence(format!(
                        "persisted SFX production job {key} has inconsistent context or kind"
                    )));
                }
            }
        }
        let mut state = record.state;
        if matches!(state.status, JobStatus::Queued | JobStatus::Running) {
            state.status = JobStatus::Failed;
            state.stage = "interrupted".to_owned();
            state.result = None;
            state.error = Some(JobError {
                code: "JOB_INTERRUPTED".to_owned(),
                message: "generation process ended before the job reached a terminal state"
                    .to_owned(),
            });
            recovered_interrupted_jobs = true;
        }
        jobs.insert(
            job_id,
            JobEntry {
                state,
                input: record.input,
                arrangement_pre_spawn: record.arrangement_pre_spawn,
                sfx_production: record.sfx_production,
                cancel_token: GenerationCancelToken::default(),
            },
        );
    }
    let batches = jobs
        .values()
        .filter_map(|entry| entry.sfx_production.as_ref())
        .map(|record| {
            (
                record.parent_request_id().to_owned(),
                record.parent_request_fingerprint_sha256().to_owned(),
            )
        })
        .collect::<std::collections::HashSet<_>>();
    for (parent_request_id, parent_fingerprint) in batches {
        find_sfx_production_batch_locked(&jobs, &parent_request_id, &parent_fingerprint)?
            .ok_or_else(|| {
                GenerationError::Persistence(format!(
                    "persisted SFX production batch {parent_request_id} disappeared during restore"
                ))
            })?;
    }
    Ok((jobs, recovered_interrupted_jobs))
}

pub(crate) fn validate_known_generation_extension(
    document: &ProjectDocument,
) -> Result<(), GenerationError> {
    restore_jobs(document).map(|_| ())
}

fn checkpoint_locked(
    inner: &GenerationServiceInner,
    jobs: &HashMap<JobId, JobEntry>,
) -> Result<(), GenerationError> {
    let ledger = PersistedGenerationLedger {
        jobs: jobs
            .iter()
            .map(|(job_id, entry)| {
                (
                    job_id.as_str().to_owned(),
                    PersistedJobRecord {
                        state: entry.state.clone(),
                        input: entry.input.clone(),
                        arrangement_pre_spawn: entry.arrangement_pre_spawn.clone(),
                        sfx_production: entry.sfx_production.clone(),
                    },
                )
            })
            .collect(),
    };
    let extension: ExtensionValue =
        serde_json::from_value(serde_json::to_value(ledger).map_err(|error| {
            GenerationError::Persistence(format!("encode generation ledger: {error}"))
        })?)
        .map_err(|error| {
            GenerationError::Persistence(format!(
                "map generation ledger into project extension: {error}"
            ))
        })?;
    let timestamp = current_timestamp();
    let mut current_document = inner.store.load().map_err(persistence_error)?;
    for _ in 0..PROJECT_DOCUMENT_CAS_RETRY_LIMIT {
        let expected_revision = current_document.revision();
        let mut next_document = current_document.document().clone();
        for (job_id, entry) in jobs {
            if let Some(result) = entry.state.result.as_ref()
                && entry.state.status == JobStatus::Succeeded
            {
                next_document
                    .upsert_asset(project_asset_for_job(job_id, result)?, timestamp.clone())
                    .map_err(|error| {
                        GenerationError::Persistence(format!("record generated asset: {error}"))
                    })?;
            }
        }
        next_document
            .set_extension(
                GENERATION_EXTENSION_KEY,
                extension.clone(),
                timestamp.clone(),
            )
            .map_err(|error| {
                GenerationError::Persistence(format!("update generation ledger: {error}"))
            })?;
        match inner
            .store
            .compare_and_swap(
                expected_revision,
                &ValidatedProjectDocument::new(next_document).map_err(persistence_error)?,
            )
            .map_err(persistence_error)?
        {
            ProjectDocumentStoreCasOutcome::Applied { document } => {
                *inner
                    .document
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = document.into_document();
                return Ok(());
            }
            ProjectDocumentStoreCasOutcome::Conflict { current } => {
                current_document = current;
            }
        }
    }
    Err(GenerationError::Persistence(format!(
        "project document compare-and-swap conflicted after {PROJECT_DOCUMENT_CAS_RETRY_LIMIT} attempts"
    )))
}

fn project_asset_for_job(
    job_id: &JobId,
    result: &JobResult,
) -> Result<ProjectAsset, GenerationError> {
    let file_name = result
        .wav_path
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or_else(|| {
            GenerationError::Persistence(format!(
                "generated output has no Unicode file name: {}",
                result.wav_path.display()
            ))
        })?;
    let channels = u8::try_from(result.channels).map_err(|_| {
        GenerationError::Persistence(format!(
            "generated channel count is invalid: {}",
            result.channels
        ))
    })?;
    ProjectAsset::new(
        AssetId::parse(document_uuid(job_id.as_str(), "asset")).map_err(|error| {
            GenerationError::Persistence(format!("create generated asset id: {error}"))
        })?,
        ProjectAssetKind::Generated,
        format!("generated/{file_name}"),
        &result.sha256,
        RightsRecordId::parse(document_uuid(job_id.as_str(), "rights")).map_err(|error| {
            GenerationError::Persistence(format!("create generated rights id: {error}"))
        })?,
        channels,
        result.frames,
    )
    .map_err(|error| GenerationError::Persistence(format!("create generated asset: {error}")))
}

fn document_uuid(value: &str, namespace: &str) -> String {
    let mut hash = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58du128;
    for byte in namespace.bytes().chain(value.bytes()) {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013bu128);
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

fn current_timestamp() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = i64::try_from(duration.as_secs()).unwrap_or(i64::MAX);
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_date_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = seconds_of_day % 3_600 / 60;
    let second = seconds_of_day % 60;
    format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z",
        duration.subsec_millis()
    )
}

fn civil_date_from_days(days_since_epoch: i64) -> (i64, i64, i64) {
    let shifted = days_since_epoch + 719_468;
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
    (year, month, day)
}

fn persistence_error(error: ProjectDocumentStoreError) -> GenerationError {
    GenerationError::Persistence(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, AtomicUsize, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    use serde_json::json;
    use timbre_domain::{ExtensionValue, ProjectDocument, ProjectId};

    use crate::{
        ArtifactConflictPolicy, ArtifactDeliveryError, ArtifactDeliveryPort,
        ArtifactDeliveryRequest, DeliveredArtifact, ModelRuntimeCapability, ModelRuntimeError,
        ModelRuntimeErrorCode, ModelRuntimeOverview, ModelRuntimePort,
        MusicArrangementPreSpawnAdmissionFailure, MusicArrangementPreSpawnAdmissionPort,
        MusicJobSubmission, ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError,
        ProjectDocumentStorePort, ValidatedProjectDocument,
    };

    use super::{
        EngineGenerationInput, EngineProgress, GENERATION_EXTENSION_KEY, GenerationCancelToken,
        GenerationEngineError, GenerationEngineErrorKind, GenerationEnginePort,
        GenerationEngineRequest, GenerationEngineResult, GenerationError, GenerationService,
        InstrumentLayer, JobId, JobStatus, MusicGenerationParams, SfxGenerationParams,
        restore_jobs,
    };

    struct MockEngine {
        calls: AtomicUsize,
        active: AtomicUsize,
        max_active: AtomicUsize,
        hold: Duration,
        requests: Mutex<Vec<GenerationEngineRequest>>,
    }

    struct MemoryProjectDocumentStore {
        document: Mutex<ProjectDocument>,
        inject_arrangement_conflict: AtomicBool,
    }

    struct RecordingModelRuntime {
        music: Mutex<Result<(), ModelRuntimeError>>,
        sound_effects: Mutex<Result<(), ModelRuntimeError>>,
        calls: Mutex<Vec<ModelRuntimeCapability>>,
    }

    struct MutablePreSpawnAdmission {
        admitted: AtomicBool,
        calls: AtomicUsize,
    }

    impl MutablePreSpawnAdmission {
        fn blocked() -> Self {
            Self {
                admitted: AtomicBool::new(false),
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl MusicArrangementPreSpawnAdmissionPort for MutablePreSpawnAdmission {
        fn revalidate_before_worker_start(
            &self,
            _submission_id: &str,
            _submission_fingerprint_sha256: &str,
        ) -> Result<(), MusicArrangementPreSpawnAdmissionFailure> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.admitted.load(Ordering::SeqCst) {
                Ok(())
            } else {
                Err(MusicArrangementPreSpawnAdmissionFailure::new(
                    "ARRANGEMENT_ROUTE_UNAVAILABLE",
                    "test live route evidence no longer closes before worker start",
                ))
            }
        }
    }

    impl RecordingModelRuntime {
        fn ready() -> Self {
            Self {
                music: Mutex::new(Ok(())),
                sound_effects: Mutex::new(Ok(())),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn with_music_error(error: ModelRuntimeError) -> Self {
            Self {
                music: Mutex::new(Err(error)),
                sound_effects: Mutex::new(Ok(())),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn with_sound_effects_error(error: ModelRuntimeError) -> Self {
            Self {
                music: Mutex::new(Ok(())),
                sound_effects: Mutex::new(Err(error)),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn set_music_error(&self, error: ModelRuntimeError) {
            *self.music.lock().expect("music admission lock") = Err(error);
        }

        fn calls(&self) -> Vec<ModelRuntimeCapability> {
            self.calls.lock().expect("admission calls lock").clone()
        }
    }

    impl ModelRuntimePort for RecordingModelRuntime {
        fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
            Err(ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackIoError,
                "test-runtime",
                ModelRuntimeCapability::Music,
                "overview is not used by this direct admission test port",
            ))
        }

        fn admit_capability(
            &self,
            capability: ModelRuntimeCapability,
        ) -> Result<(), ModelRuntimeError> {
            self.calls
                .lock()
                .expect("admission calls lock")
                .push(capability);
            match capability {
                ModelRuntimeCapability::Music => {
                    self.music.lock().expect("music admission lock").clone()
                }
                ModelRuntimeCapability::SoundEffects => self
                    .sound_effects
                    .lock()
                    .expect("sound-effects admission lock")
                    .clone(),
            }
        }
    }

    #[derive(Debug, Default)]
    struct MockArtifactDelivery {
        calls: AtomicUsize,
    }

    impl ArtifactDeliveryPort for MockArtifactDelivery {
        fn deliver(
            &self,
            _source_path: &std::path::Path,
            request: &ArtifactDeliveryRequest,
            expected_bytes: u64,
            expected_sha256: &str,
        ) -> Result<DeliveredArtifact, ArtifactDeliveryError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(DeliveredArtifact {
                root_id: request.root_id.clone(),
                relative_path: request.relative_path.clone(),
                path: PathBuf::from("C:/controller-output").join(&request.relative_path),
                bytes: expected_bytes,
                sha256: expected_sha256.to_owned(),
            })
        }
    }

    impl MemoryProjectDocumentStore {
        fn new() -> Self {
            Self {
                document: Mutex::new(
                    ProjectDocument::empty(
                        ProjectId::parse("550e8400-e29b-41d4-a716-446655440000")
                            .expect("project id"),
                        "Generation Tests",
                        "2026-08-02T12:00:00Z",
                    )
                    .expect("project document"),
                ),
                inject_arrangement_conflict: AtomicBool::new(false),
            }
        }
    }

    impl ProjectDocumentStorePort for MemoryProjectDocumentStore {
        fn load(&self) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
            ValidatedProjectDocument::new(
                self.document
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
            )
        }

        fn compare_and_swap(
            &self,
            expected_revision: timbre_domain::ProjectRevision,
            document: &ValidatedProjectDocument,
        ) -> Result<ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError> {
            if document.revision() <= expected_revision {
                return Err(ProjectDocumentStoreError::new(
                    "compare-and-swap document revision must advance expected revision",
                ));
            }
            let mut current = self
                .document
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if self
                .inject_arrangement_conflict
                .swap(false, Ordering::SeqCst)
            {
                let extension = serde_json::from_value::<ExtensionValue>(serde_json::json!({
                    "schema_version": "1.0.0",
                    "records": {}
                }))
                .expect("arrangement extension");
                current
                    .set_extension(
                        "timbre.music-arrangement",
                        extension,
                        "2026-08-10T00:00:00Z",
                    )
                    .expect("inject arrangement extension");
                return Ok(ProjectDocumentStoreCasOutcome::Conflict {
                    current: ValidatedProjectDocument::new(current.clone())?,
                });
            }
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

    impl MockEngine {
        fn new(hold: Duration) -> Self {
            Self {
                calls: AtomicUsize::new(0),
                active: AtomicUsize::new(0),
                max_active: AtomicUsize::new(0),
                hold,
                requests: Mutex::new(Vec::new()),
            }
        }
    }

    impl GenerationEnginePort for MockEngine {
        fn run(
            &self,
            request: GenerationEngineRequest,
            progress: &mut dyn FnMut(EngineProgress),
            cancel_token: &GenerationCancelToken,
        ) -> Result<GenerationEngineResult, GenerationEngineError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.requests
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(request.clone());
            let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_active.fetch_max(active, Ordering::SeqCst);
            progress(EngineProgress {
                fraction: 0.4,
                stage: "generating".to_owned(),
            });
            let started = Instant::now();
            while started.elapsed() < self.hold {
                if cancel_token.is_cancelled() {
                    self.active.fetch_sub(1, Ordering::SeqCst);
                    return Err(GenerationEngineError::new(
                        GenerationEngineErrorKind::Cancelled,
                        "cancelled by test",
                    ));
                }
                thread::sleep(Duration::from_millis(2));
            }
            self.active.fetch_sub(1, Ordering::SeqCst);
            Ok(GenerationEngineResult {
                wav_path: request.output_path,
                sample_rate_hz: 48_000,
                channels: 2,
                sample_width_bits: 24,
                frames: 480,
                bytes: 2_924,
                sha256: "a".repeat(64),
                engine: match request.input {
                    EngineGenerationInput::Music(_) => "acestep",
                    EngineGenerationInput::Sfx(_) => "stable_audio_3",
                }
                .to_owned(),
                elapsed_seconds: self.hold.as_secs_f64(),
                generation_seconds: self.hold.as_secs_f64(),
                gpu_peak_allocated_bytes: 1,
                gpu_peak_reserved_bytes: 1,
                gpu_name: "mock GPU".to_owned(),
                runtime_revision: "mock-runtime".to_owned(),
                model_revision: "mock-model".to_owned(),
                mastering: None,
            })
        }
    }

    fn service(engine: Arc<MockEngine>) -> GenerationService {
        service_with_store(engine, Arc::new(MemoryProjectDocumentStore::new()))
    }

    fn service_with_store(
        engine: Arc<MockEngine>,
        store: Arc<dyn ProjectDocumentStorePort>,
    ) -> GenerationService {
        let output = std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("generation-tests");
        GenerationService::new_for_tests_without_model_runtime_admission(engine, output, store)
            .expect("generation service")
    }

    fn service_with_runtime(
        engine: Arc<MockEngine>,
        store: Arc<dyn ProjectDocumentStorePort>,
        runtime: Arc<dyn ModelRuntimePort>,
    ) -> GenerationService {
        let output = std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("generation-runtime-admission-tests");
        GenerationService::new(engine, output, store, runtime).expect("generation service")
    }

    fn service_with_pre_spawn(
        engine: Arc<MockEngine>,
        store: Arc<dyn ProjectDocumentStorePort>,
        runtime: Arc<dyn ModelRuntimePort>,
        pre_spawn: Arc<dyn MusicArrangementPreSpawnAdmissionPort>,
    ) -> GenerationService {
        let output = std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("generation-pre-spawn-admission-tests");
        GenerationService::new_with_music_arrangement_pre_spawn(
            engine, output, store, runtime, pre_spawn,
        )
        .expect("generation service")
    }

    fn valid_sfx() -> SfxGenerationParams {
        SfxGenerationParams {
            prompt: "A short metallic confirmation chime".to_owned(),
            ..SfxGenerationParams::default()
        }
    }

    fn valid_music() -> MusicGenerationParams {
        MusicGenerationParams {
            prompt: "Warm orchestral underscore".to_owned(),
            ..MusicGenerationParams::default()
        }
    }

    fn music_submission(request_id: &str, prompt: &str) -> MusicJobSubmission {
        MusicJobSubmission {
            request_id: request_id.to_owned(),
            payload_fingerprint: None,
            workflow_id: Some("workflow-42".to_owned()),
            params: MusicGenerationParams {
                prompt: prompt.to_owned(),
                ..MusicGenerationParams::default()
            },
            delivery: Some(ArtifactDeliveryRequest {
                root_id: "controller".to_owned(),
                relative_path: "audio/background/theme.wav".to_owned(),
                conflict_policy: ArtifactConflictPolicy::Fail,
            }),
        }
    }

    fn arranged_music_submission() -> MusicJobSubmission {
        MusicJobSubmission {
            request_id: "music-candidate-0123456789abcdef".to_owned(),
            payload_fingerprint: Some("a".repeat(64)),
            workflow_id: Some("workflow-arranged-42".to_owned()),
            params: valid_music(),
            delivery: None,
        }
    }

    fn wait_for_status(
        service: &GenerationService,
        job_id: &JobId,
        expected: JobStatus,
    ) -> super::JobState {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let state = service.get_job(job_id).expect("job state");
            if state.status == expected {
                return state;
            }
            assert!(Instant::now() < deadline, "job did not reach {expected:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn shared_dtos_apply_defaults_and_reject_invalid_ranges() {
        let json = r#"{"prompt":"quiet rain"}"#;
        let sfx: SfxGenerationParams = serde_json::from_str(json).expect("SFX DTO");
        assert_eq!(sfx.duration_seconds, 2.7);
        assert_eq!(sfx.steps, 8);
        assert_eq!(sfx.cfg, 1.0);
        assert_eq!(
            sfx.mastering_profile,
            super::SfxMasteringProfile::GeneralTransparent
        );
        assert!(sfx.validate().is_ok());

        for profile in super::SfxMasteringProfile::ALL {
            let request = SfxGenerationParams {
                mastering_profile: profile,
                ..sfx.clone()
            };
            let encoded = serde_json::to_value(&request).expect("serialize SFX profile");
            assert_eq!(encoded["masteringProfile"], profile.as_str());
            let decoded: SfxGenerationParams =
                serde_json::from_value(encoded).expect("deserialize SFX profile");
            assert_eq!(decoded.mastering_profile, profile);
        }
        assert!(
            serde_json::from_str::<SfxGenerationParams>(
                r#"{"prompt":"quiet rain","masteringProfile":"auto"}"#
            )
            .is_err()
        );

        let music: MusicGenerationParams = serde_json::from_str(json).expect("music DTO");
        assert_eq!(music.steps, 64);
        assert_eq!(music.guidance, 8.0);
        assert!(music.instrumental);
        assert_eq!(music.instrument_layer, None);
        assert_eq!(
            serde_json::to_value(&music).expect("serialize music DTO")["instrumental"],
            true
        );
        assert!(music.validate().is_ok());
        assert!(
            MusicGenerationParams {
                prompt: "orchestral score".to_owned(),
                lyrics: "Sing these English words".to_owned(),
                instrumental: true,
                ..MusicGenerationParams::default()
            }
            .validate()
            .is_ok()
        );

        let invalid_music = MusicGenerationParams {
            duration_seconds: 0.5,
            ..music
        };
        assert!(matches!(
            invalid_music.validate(),
            Err(GenerationError::InvalidParams {
                field: "durationSeconds",
                ..
            })
        ));
        let unsafe_sfx = SfxGenerationParams {
            prompt: "https://example.invalid/audio".to_owned(),
            ..valid_sfx()
        };
        assert!(unsafe_sfx.validate().is_err());
        assert!(serde_json::from_str::<JobId>(r#""../unsafe""#).is_err());
    }

    #[test]
    fn vocal_music_requires_local_lm_thinking() {
        let invalid = MusicGenerationParams {
            prompt: "warm female lead vocal".to_owned(),
            lyrics: "[Verse]\nAh".to_owned(),
            instrumental: false,
            lm_thinking: false,
            ..MusicGenerationParams::default()
        };

        assert!(matches!(
            invalid.validate(),
            Err(GenerationError::InvalidParams {
                field: "lmThinking",
                ..
            })
        ));

        assert!(
            MusicGenerationParams {
                lm_thinking: true,
                ..invalid
            }
            .validate()
            .is_ok()
        );
    }

    #[test]
    fn section_tagged_music_lyrics_allow_line_breaks_but_reject_other_controls() {
        let valid = MusicGenerationParams {
            lyrics: "[Intro]\r\n[Verse]\nAh".to_owned(),
            ..valid_music()
        };
        assert!(valid.validate().is_ok());

        for lyrics in ["[Verse]\tAh", "[Verse]\0Ah"] {
            let invalid = MusicGenerationParams {
                lyrics: lyrics.to_owned(),
                ..valid_music()
            };
            assert!(matches!(
                invalid.validate(),
                Err(GenerationError::InvalidParams {
                    field: "lyrics",
                    ..
                })
            ));
        }
    }

    #[test]
    fn music_dto_without_instrument_layer_defaults_to_none() {
        let params: MusicGenerationParams =
            serde_json::from_str(r#"{"prompt":"quiet strings"}"#).expect("legacy music DTO");

        assert_eq!(params.instrument_layer, None);
        assert!(params.validate().is_ok());
    }

    #[test]
    fn valid_instrument_layer_round_trips_with_camel_case_fields() {
        let params: MusicGenerationParams = serde_json::from_str(
            r#"{
                "prompt":"epic support bed",
                "instrumentLayer":{
                    "preset":"epic-orchestral",
                    "gainDb":-8.5
                }
            }"#,
        )
        .expect("music DTO with instrument layer");

        assert_eq!(
            params.instrument_layer,
            Some(InstrumentLayer {
                preset: "epic-orchestral".to_owned(),
                gain_db: -8.5,
            })
        );
        assert!(params.validate().is_ok());

        let value = serde_json::to_value(&params).expect("serialize music DTO");
        assert_eq!(value["instrumentLayer"]["preset"], "epic-orchestral");
        assert_eq!(value["instrumentLayer"]["gainDb"], -8.5);
        assert!(value["instrumentLayer"].get("gain_db").is_none());
        let round_trip: MusicGenerationParams =
            serde_json::from_value(value).expect("round-trip music DTO");
        assert_eq!(round_trip, params);

        let defaulted: MusicGenerationParams = serde_json::from_str(
            r#"{
                "prompt":"warm support bed",
                "instrumentLayer":{"preset":"warm-underscore"}
            }"#,
        )
        .expect("instrument layer default gain");
        assert_eq!(
            defaulted
                .instrument_layer
                .as_ref()
                .map(|layer| layer.gain_db),
            Some(-6.0)
        );
        assert!(defaulted.validate().is_ok());
    }

    #[test]
    fn unknown_instrument_layer_preset_is_rejected() {
        let params = MusicGenerationParams {
            instrument_layer: Some(InstrumentLayer {
                preset: "custom-solo".to_owned(),
                gain_db: -12.0,
            }),
            ..valid_music()
        };

        assert!(matches!(
            params.validate(),
            Err(GenerationError::InvalidParams {
                field: "instrumentLayer.preset",
                ..
            })
        ));
    }

    #[test]
    fn every_1_1_instrument_layer_preset_is_accepted() {
        assert_eq!(super::INSTRUMENT_LAYER_PRESETS.len(), 5);
        for preset in super::INSTRUMENT_LAYER_PRESETS {
            let params = MusicGenerationParams {
                instrument_layer: Some(InstrumentLayer {
                    preset: preset.to_owned(),
                    gain_db: -6.0,
                }),
                ..valid_music()
            };
            assert!(params.validate().is_ok(), "preset {preset}");
        }
    }

    #[test]
    fn instrument_layer_gain_must_be_finite_and_within_support_range() {
        for gain_db in [-24.0, 0.0] {
            let params = MusicGenerationParams {
                instrument_layer: Some(InstrumentLayer {
                    preset: "atmospheric-shimmer".to_owned(),
                    gain_db,
                }),
                ..valid_music()
            };
            assert!(params.validate().is_ok(), "boundary gain {gain_db}");
        }

        for gain_db in [
            -24.000_001,
            f64::EPSILON,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            let params = MusicGenerationParams {
                instrument_layer: Some(InstrumentLayer {
                    preset: "atmospheric-shimmer".to_owned(),
                    gain_db,
                }),
                ..valid_music()
            };
            assert!(
                matches!(
                    params.validate(),
                    Err(GenerationError::InvalidParams {
                        field: "instrumentLayer.gainDb",
                        ..
                    })
                ),
                "invalid gain {gain_db:?}"
            );
        }
    }

    #[test]
    fn instrument_layer_rejects_unknown_json_fields() {
        let json = r#"{
            "prompt":"unsafe custom layer",
            "instrumentLayer":{
                "preset":"warm-underscore",
                "gainDb":-6.0,
                "sfzPath":"C:\\untrusted\\instrument.sfz"
            }
        }"#;

        assert!(serde_json::from_str::<MusicGenerationParams>(json).is_err());
    }

    #[test]
    fn invalid_instrument_layer_does_not_reach_engine() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let service = service(Arc::clone(&engine));
        let invalid = MusicGenerationParams {
            instrument_layer: Some(InstrumentLayer {
                preset: "unapproved-preset".to_owned(),
                gain_db: -6.0,
            }),
            ..valid_music()
        };

        assert!(matches!(
            service.generate_music(invalid),
            Err(GenerationError::InvalidParams {
                field: "instrumentLayer.preset",
                ..
            })
        ));
        assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
        assert!(service.list_jobs().is_empty());
    }

    #[test]
    fn instrument_layer_flows_to_engine_request() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let service = service(Arc::clone(&engine));
        let layer = InstrumentLayer {
            preset: "warm-underscore".to_owned(),
            gain_db: -9.0,
        };
        let params = MusicGenerationParams {
            instrument_layer: Some(layer.clone()),
            ..valid_music()
        };

        let job_id = service.generate_music(params).expect("queued music job");
        let _ = wait_for_status(&service, &job_id, JobStatus::Succeeded);
        let requests = engine
            .requests
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(requests.len(), 1);
        let EngineGenerationInput::Music(params) = &requests[0].input else {
            panic!("expected music engine request");
        };
        assert_eq!(params.instrument_layer.as_ref(), Some(&layer));
    }

    #[test]
    fn legacy_music_ledger_without_instrument_layer_is_restored_and_interruption_is_persisted() {
        let mut document = ProjectDocument::empty(
            ProjectId::parse("550e8400-e29b-41d4-a716-446655440000").expect("project id"),
            "Legacy Generation Ledger",
            "2026-08-02T12:00:00Z",
        )
        .expect("project document");
        let extension: ExtensionValue = serde_json::from_value(json!({
            "jobs": {
                "legacy-music-job": {
                    "state": {
                        "jobId": "legacy-music-job",
                        "kind": "music",
                        "status": "queued",
                        "progress": 0.0,
                        "stage": "queued",
                        "result": null,
                        "error": null
                    },
                    "input": {
                        "kind": "music",
                        "params": {
                            "prompt": "legacy orchestral score",
                            "lyrics": "[Instrumental]",
                            "instrumental": true,
                            "durationSeconds": 10.0,
                            "seed": 1,
                            "steps": 64,
                            "guidance": 8.0,
                            "bpm": 112,
                            "key": "D minor",
                            "structure": "4",
                            "lmThinking": false
                        }
                    }
                }
            }
        }))
        .expect("legacy generation extension");
        document
            .set_extension(GENERATION_EXTENSION_KEY, extension, "2026-08-02T12:00:01Z")
            .expect("set legacy generation extension");

        let store = Arc::new(MemoryProjectDocumentStore {
            document: Mutex::new(document),
            inject_arrangement_conflict: AtomicBool::new(false),
        });
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let service = service_with_store(engine, store.clone());
        let job_id = JobId::parse("legacy-music-job").expect("legacy job id");
        let state = service.get_job(&job_id).expect("restored legacy music job");
        assert_eq!(state.status, JobStatus::Failed);
        assert_eq!(state.stage, "interrupted");
        assert_eq!(
            state.error.as_ref().map(|error| error.code.as_str()),
            Some("JOB_INTERRUPTED")
        );

        let persisted_document = store.load().expect("load recovery checkpoint");
        let (persisted_jobs, recovered_again) =
            restore_jobs(&persisted_document).expect("restore recovery checkpoint");
        let entry = persisted_jobs.get(&job_id).expect("persisted legacy job");
        let EngineGenerationInput::Music(params) = &entry.input else {
            panic!("expected restored music input");
        };
        assert_eq!(params.instrument_layer, None);
        assert!(params.validate().is_ok());
        assert!(!recovered_again);
        assert_eq!(entry.state.status, JobStatus::Failed);
        assert_eq!(entry.state.stage, "interrupted");
    }

    #[test]
    fn generate_sfx_reports_progress_and_success() {
        let engine = Arc::new(MockEngine::new(Duration::from_millis(10)));
        let service = service(Arc::clone(&engine));
        let job_id = service.generate_sfx(valid_sfx()).expect("queued job");
        let state = wait_for_status(&service, &job_id, JobStatus::Succeeded);

        assert_eq!(state.progress, 1.0);
        assert_eq!(state.stage, "complete");
        assert_eq!(
            state.result.as_ref().map(|result| result.engine.as_str()),
            Some("stable_audio_3")
        );
        assert_eq!(engine.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn generation_checkpoint_retries_cas_without_losing_arrangement_extension() {
        let engine = Arc::new(MockEngine::new(Duration::from_millis(10)));
        let store = Arc::new(MemoryProjectDocumentStore::new());
        store
            .inject_arrangement_conflict
            .store(true, Ordering::SeqCst);
        let service = service_with_store(engine, store.clone());
        let job_id = service.generate_sfx(valid_sfx()).expect("queued job");
        let _ = wait_for_status(&service, &job_id, JobStatus::Succeeded);

        let document = store.load().expect("checkpointed document");
        assert!(document.extensions().contains_key(GENERATION_EXTENSION_KEY));
        assert!(
            document
                .extensions()
                .contains_key("timbre.music-arrangement"),
            "the generation CAS retry must preserve a concurrently committed arrangement extension"
        );
    }

    #[test]
    fn cancel_running_job_is_terminal_and_reaches_engine_token() {
        let engine = Arc::new(MockEngine::new(Duration::from_millis(250)));
        let service = service(Arc::clone(&engine));
        let job_id = service.generate_sfx(valid_sfx()).expect("queued job");
        let _ = wait_for_status(&service, &job_id, JobStatus::Running);

        let cancelled = service.cancel_job(&job_id).expect("cancel job");
        assert_eq!(cancelled.status, JobStatus::Cancelled);
        thread::sleep(Duration::from_millis(30));
        assert_eq!(
            service.get_job(&job_id).expect("job state").status,
            JobStatus::Cancelled
        );
        assert_eq!(engine.active.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn dispatcher_serializes_gpu_jobs() {
        let engine = Arc::new(MockEngine::new(Duration::from_millis(30)));
        let service = service(Arc::clone(&engine));
        let first = service.generate_sfx(valid_sfx()).expect("first job");
        let second = service.generate_sfx(valid_sfx()).expect("second job");

        let _ = wait_for_status(&service, &first, JobStatus::Succeeded);
        let _ = wait_for_status(&service, &second, JobStatus::Succeeded);
        assert_eq!(engine.calls.load(Ordering::SeqCst), 2);
        assert_eq!(engine.max_active.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn controller_request_id_is_idempotent_and_conflicting_payloads_fail() {
        let engine = Arc::new(MockEngine::new(Duration::from_millis(10)));
        let delivery = Arc::new(MockArtifactDelivery::default());
        let output = std::env::current_dir()
            .expect("current directory")
            .join("target")
            .join("generation-idempotency-tests");
        let service =
            GenerationService::with_artifact_delivery_for_tests_without_model_runtime_admission(
                engine.clone(),
                output,
                Arc::new(MemoryProjectDocumentStore::new()),
                delivery.clone(),
            )
            .expect("generation service with delivery");
        let submission = music_submission("workflow-42-music-01", "warm orchestral score");

        let first = service
            .submit_music(submission.clone())
            .expect("first submission");
        let repeated = service
            .submit_music(submission)
            .expect("idempotent submission");
        assert_eq!(repeated, first);
        assert!(matches!(
            service.submit_music(music_submission(
                "workflow-42-music-01",
                "different payload"
            )),
            Err(GenerationError::RequestConflict(request_id))
                if request_id == "workflow-42-music-01"
        ));

        let completed = wait_for_status(&service, &first, JobStatus::Succeeded);
        assert_eq!(engine.calls.load(Ordering::SeqCst), 1);
        assert_eq!(delivery.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            completed
                .result
                .as_ref()
                .and_then(|result| result.delivered_artifact.as_ref())
                .map(|artifact| artifact.relative_path.as_str()),
            Some("audio/background/theme.wav")
        );
        assert_eq!(
            completed
                .context
                .as_ref()
                .map(|context| context.request_id.as_str()),
            Some("workflow-42-music-01")
        );
    }

    #[test]
    fn prepared_request_fingerprint_can_short_circuit_expensive_work() {
        let service = service(Arc::new(MockEngine::new(Duration::from_millis(10))));
        let mut submission = music_submission("expert-request-1", "translated prompt");
        submission.delivery = None;
        submission.payload_fingerprint = Some("a".repeat(64));
        let context = submission.context();
        assert_eq!(service.find_request(&context).expect("new request"), None);

        let job_id = service
            .submit_music(submission)
            .expect("prepared expert submission");
        assert_eq!(
            service.find_request(&context).expect("existing request"),
            Some(job_id)
        );

        let mut conflicting_context = context;
        conflicting_context.payload_fingerprint = Some("b".repeat(64));
        assert!(matches!(
            service.find_request(&conflicting_context),
            Err(GenerationError::RequestConflict(request_id)) if request_id == "expert-request-1"
        ));
    }

    #[test]
    fn controller_delivery_request_fails_closed_without_a_delivery_adapter() {
        let service = service(Arc::new(MockEngine::new(Duration::ZERO)));
        let job_id = service
            .submit_music(music_submission(
                "workflow-42-music-no-delivery",
                "quiet strings",
            ))
            .expect("submission is queued before delivery");

        let failed = wait_for_status(&service, &job_id, JobStatus::Failed);
        assert_eq!(
            failed.error.as_ref().map(|error| error.code.as_str()),
            Some("ARTIFACT_DELIVERY_INVALID")
        );
        assert!(failed.result.is_none());
    }

    #[test]
    fn modelpack_admission_blocks_music_before_job_ledger_or_dispatcher_side_effects() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let store = Arc::new(MemoryProjectDocumentStore::new());
        let runtime = Arc::new(RecordingModelRuntime::with_music_error(
            ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackNotInstalled,
                "acestep-1.5-music",
                ModelRuntimeCapability::Music,
                "unpack the music ModelPack first",
            ),
        ));
        let service = service_with_runtime(engine.clone(), store.clone(), runtime.clone());

        let error = service
            .generate_music(valid_music())
            .expect_err("missing music ModelPack must block before queueing");

        assert_eq!(error.stable_code(), "MODELPACK_NOT_INSTALLED");
        assert!(matches!(error, GenerationError::ModelRuntime(_)));
        let submission_error = service
            .submit_music(music_submission("missing-music-model", "warm strings"))
            .expect_err("missing music ModelPack must block submit before queueing");

        assert_eq!(submission_error.stable_code(), "MODELPACK_NOT_INSTALLED");
        assert!(matches!(submission_error, GenerationError::ModelRuntime(_)));
        assert_eq!(
            runtime.calls(),
            vec![ModelRuntimeCapability::Music, ModelRuntimeCapability::Music]
        );
        assert!(service.list_jobs().is_empty());
        assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
        assert!(
            store
                .load()
                .expect("document")
                .extensions()
                .get(GENERATION_EXTENSION_KEY)
                .is_none()
        );
    }

    #[test]
    fn pre_spawn_live_failure_keeps_worker_at_zero_and_retries_the_same_logical_job() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let store = Arc::new(MemoryProjectDocumentStore::new());
        let runtime = Arc::new(RecordingModelRuntime::ready());
        let pre_spawn = Arc::new(MutablePreSpawnAdmission::blocked());
        let service =
            service_with_pre_spawn(engine.clone(), store, runtime.clone(), pre_spawn.clone());
        let submission = arranged_music_submission();

        let job_id = service
            .submit_arranged_music(
                submission.clone(),
                "music-candidate-0123456789abcdef",
                &"a".repeat(64),
            )
            .expect("arranged job enters the durable queue before live pre-spawn review");
        let failed = wait_for_status(&service, &job_id, JobStatus::Failed);
        assert_eq!(failed.stage, "pre_spawn_failed");
        assert_eq!(
            failed.error.as_ref().map(|error| error.code.as_str()),
            Some("ARRANGEMENT_ROUTE_UNAVAILABLE")
        );
        assert_eq!(
            engine.calls.load(Ordering::SeqCst),
            0,
            "pre-spawn failure must not call the engine"
        );
        assert_eq!(
            service.list_jobs().len(),
            1,
            "failure remains one durable logical job"
        );

        pre_spawn.admitted.store(true, Ordering::SeqCst);
        let retried = service
            .retry_arranged_music(
                submission,
                "music-candidate-0123456789abcdef",
                &"a".repeat(64),
            )
            .expect("restored trusted evidence requeues the existing logical job")
            .expect("only pre-spawn failed entries are retryable");
        assert_eq!(
            retried, job_id,
            "recovery must not create a second job identity"
        );
        let succeeded = wait_for_status(&service, &job_id, JobStatus::Succeeded);
        assert_eq!(succeeded.error, None);
        assert_eq!(
            engine.calls.load(Ordering::SeqCst),
            1,
            "exactly one worker run follows live recovery"
        );
        assert_eq!(
            service.list_jobs().len(),
            1,
            "recovery retains the same durable job record"
        );
        assert!(pre_spawn.calls.load(Ordering::SeqCst) >= 2);
        assert_eq!(
            runtime.calls(),
            vec![ModelRuntimeCapability::Music, ModelRuntimeCapability::Music],
            "initial queue and same-job retry each recheck the coarse ModelPack gate"
        );
    }

    #[test]
    fn invalid_local_params_are_rejected_before_modelpack_admission() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let runtime = Arc::new(RecordingModelRuntime::with_music_error(
            ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackNotInstalled,
                "acestep-1.5-music",
                ModelRuntimeCapability::Music,
                "this error must not mask invalid local parameters",
            ),
        ));
        let service = service_with_runtime(
            engine.clone(),
            Arc::new(MemoryProjectDocumentStore::new()),
            runtime.clone(),
        );

        let error = service
            .generate_music(MusicGenerationParams {
                prompt: " ".to_owned(),
                ..MusicGenerationParams::default()
            })
            .expect_err("invalid local parameters must win before admission");

        assert_eq!(error.stable_code(), "GENERATION_INVALID_PARAMS");
        assert!(runtime.calls().is_empty());
        assert!(service.list_jobs().is_empty());
        assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn sound_effect_admission_is_independent_from_music() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let runtime = Arc::new(RecordingModelRuntime::with_sound_effects_error(
            ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackInvalid,
                "stable-audio-3-small-sfx",
                ModelRuntimeCapability::SoundEffects,
                "the sound-effect ModelPack integrity check failed",
            ),
        ));
        let service = service_with_runtime(
            engine.clone(),
            Arc::new(MemoryProjectDocumentStore::new()),
            runtime.clone(),
        );

        let music = service
            .generate_music(valid_music())
            .expect("ready music capability must still queue");
        let _ = wait_for_status(&service, &music, JobStatus::Succeeded);
        let error = service
            .generate_sfx(valid_sfx())
            .expect_err("invalid SFX ModelPack must block only SFX");

        assert_eq!(error.stable_code(), "MODELPACK_INVALID");
        assert_eq!(
            runtime.calls(),
            vec![
                ModelRuntimeCapability::Music,
                ModelRuntimeCapability::SoundEffects
            ]
        );
        assert_eq!(service.list_jobs().len(), 1);
        assert_eq!(engine.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn idempotent_submission_returns_existing_job_without_a_second_admission() {
        let engine = Arc::new(MockEngine::new(Duration::from_millis(50)));
        let runtime = Arc::new(RecordingModelRuntime::ready());
        let service = service_with_runtime(
            engine,
            Arc::new(MemoryProjectDocumentStore::new()),
            runtime.clone(),
        );
        let submission = music_submission("admission-idempotency", "warm strings");

        let first = service
            .submit_music(submission.clone())
            .expect("first submission");
        runtime.set_music_error(ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackNotInstalled,
            "acestep-1.5-music",
            ModelRuntimeCapability::Music,
            "the fixture removed the ModelPack after the original request",
        ));
        let repeated = service
            .submit_music(submission)
            .expect("existing idempotent request must not be re-admitted as a new job");

        assert_eq!(repeated, first);
        assert_eq!(runtime.calls(), vec![ModelRuntimeCapability::Music]);
        assert_eq!(service.list_jobs().len(), 1);
    }

    #[test]
    fn invalid_params_do_not_reach_engine() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let service = service(Arc::clone(&engine));
        let invalid = SfxGenerationParams {
            prompt: " ".to_owned(),
            ..valid_sfx()
        };

        assert!(service.generate_sfx(invalid).is_err());
        assert_eq!(engine.calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn unknown_job_is_classified() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        let service = service(engine);
        let missing = JobId::parse("missing-job").expect("job id");
        assert!(matches!(
            service.get_job(&missing),
            Err(GenerationError::JobNotFound(id)) if id == missing
        ));
    }

    #[test]
    fn output_directory_must_be_absolute() {
        let engine = Arc::new(MockEngine::new(Duration::ZERO));
        assert!(matches!(
            GenerationService::new_for_tests_without_model_runtime_admission(
                engine,
                PathBuf::from("relative"),
                Arc::new(MemoryProjectDocumentStore::new())
            ),
            Err(GenerationError::InvalidOutputDirectory(_))
        ));
    }

    #[test]
    fn completed_job_is_restored_by_a_new_service_instance() {
        let store = Arc::new(MemoryProjectDocumentStore::new());
        let first = service_with_store(
            Arc::new(MockEngine::new(Duration::from_millis(10))),
            store.clone(),
        );
        let job_id = first.generate_sfx(valid_sfx()).expect("queued job");
        let completed = wait_for_status(&first, &job_id, JobStatus::Succeeded);
        assert_eq!(
            completed.result.as_ref().map(|result| result.frames),
            Some(480)
        );
        assert_eq!(store.load().expect("persisted document").assets().len(), 1);
        drop(first);

        let restarted = service_with_store(Arc::new(MockEngine::new(Duration::ZERO)), store);
        let restored = restarted.get_job(&job_id).expect("restored job");
        assert_eq!(restored, completed);
        assert_eq!(restored.status, JobStatus::Succeeded);
        assert!(restored.result.is_some());
    }
}
