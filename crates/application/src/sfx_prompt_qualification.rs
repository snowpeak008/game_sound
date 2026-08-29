use serde::{Deserialize, Serialize};

pub const SFX_NATIVE_PROMPT_SCHEMA_VERSION: &str = "1.0.0";
pub const SFX_NATIVE_PROMPT_COMPILER_VERSION: &str = "sfx-native-caption-compiler-v1";
pub const SFX_NATIVE_DURATION_POLICY_VERSION: &str = "sfx-native-duration-policy-v1";
pub const SFX_PERCEPTUAL_EVALUATOR_SCHEMA_VERSION: &str = "1.0.0";

/// Frozen model-native captions evaluated by Batch 6C. This is an internal diagnostic enum and is
/// intentionally absent from public production request DTOs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxNativeCaptionProfileV1 {
    MetadataSfxTagged,
    NaturalSfxCaption,
    ConciseEventCaption,
}

impl SfxNativeCaptionProfileV1 {
    pub const ALL: [Self; 3] = [
        Self::MetadataSfxTagged,
        Self::NaturalSfxCaption,
        Self::ConciseEventCaption,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxNativeDurationClassV1 {
    EventWindowSearch,
    AmbienceLoop,
}

/// Frozen render-window policy. Cropping is never authorized from this contract alone: an event
/// detector must first locate the onset/body/tail, while ambience must retain the full loop window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxNativeDurationPolicyV1 {
    pub schema_version: String,
    pub policy_version: String,
    pub class: SfxNativeDurationClassV1,
    pub target_ms: u32,
    pub render_windows_ms: Vec<u32>,
    pub event_crop_analysis_required: bool,
    pub stationarity_analysis_required: bool,
    pub dominant_event_analysis_required: bool,
    pub loop_seam_analysis_required: bool,
}

/// Private compiler output. Generation text and independent evaluation text are deliberately
/// separate so an evaluator cannot score a sample against the exact wording used to generate it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxNativePromptCandidateV1 {
    pub schema_version: String,
    pub compiler_version: String,
    pub profile: SfxNativeCaptionProfileV1,
    pub intent_sha256: String,
    pub generation_caption: String,
    pub generation_caption_sha256: String,
    pub evaluation_positive_caption: String,
    pub confuser_captions: Vec<String>,
    pub duration_policy: SfxNativeDurationPolicyV1,
    pub local_tokenizer_validation_required: bool,
    pub diagnostic_candidate_passed: bool,
    pub qualification_granted: bool,
}

/// Hash-bound request consumed by local perceptual evaluators after artifact/signal QA succeeds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxPerceptualEvaluationRequestV1 {
    pub schema_version: String,
    pub evaluation_id: String,
    pub trial_id: String,
    pub artifact_sha256: String,
    pub intent_sha256: String,
    pub prompt_profile: SfxNativeCaptionProfileV1,
    pub compiler_version: String,
    pub generation_caption_sha256: String,
    pub evaluation_positive_caption: String,
    pub confuser_captions: Vec<String>,
    pub evaluator_profile_sha256: String,
    pub signal_qa_passed: bool,
    pub qualification_granted: bool,
}

/// Fixed-point scores avoid floating-point ambiguity in canonical identity and evidence hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxPerceptualEvaluationResultV1 {
    pub schema_version: String,
    pub evaluation_id: String,
    pub artifact_sha256: String,
    pub evaluator_profile_sha256: String,
    pub positive_similarity_micros: i32,
    pub strongest_confuser_similarity_micros: i32,
    pub semantic_margin_micros: i32,
    pub production_quality_micros: u32,
    pub content_usefulness_micros: u32,
    pub content_enjoyment_micros: u32,
    pub structural_check_passed: bool,
    pub accepted_by_automatic_gate: bool,
    pub qualification_granted: bool,
}
