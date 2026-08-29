use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

pub const SFX_PRODUCTION_SCHEMA_VERSION: &str = "1.0.0";
pub const SFX_PRODUCTION_MIN_CANDIDATES: u8 = 2;
pub const SFX_PRODUCTION_MAX_CANDIDATES: u8 = 8;

/// Strict model-independent request accepted by the production SFX application entry.
///
/// Provider-native controls deliberately do not exist on this DTO. `deny_unknown_fields`
/// therefore rejects prompt, negative prompt, seed, steps, CFG, sampler, model path, checkpoint,
/// runtime profile, and provider identity when they arrive from JSON/IPC/MCP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProductionRequestV1 {
    pub schema_version: String,
    pub request_id: String,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub workflow_id: Option<String>,
    pub candidate_count: u8,
    pub intent: SfxProductionIntentV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxProductionIntentV1 {
    pub schema_version: String,
    pub intent_id: String,
    pub event_key: String,
    pub locale: SfxIntentLocale,
    pub category: SfxCategory,
    pub use_case: SfxUseCase,
    pub design: SfxDesignIntent,
    pub constraints: SfxDesignConstraints,
    pub layer_roles: Vec<SfxLayerRole>,
    pub mastering_profile: SfxProductionMasteringProfile,
    pub human_review_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SfxIntentLocale {
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxCategory {
    Ui,
    Action,
    Skill,
    Weapon,
    Impact,
    Foley,
    Ambience,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxUseCase {
    OneShot,
    Sequence,
    Loop,
    IsolatedLayer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxDesignIntent {
    pub source: String,
    pub action: String,
    pub object: String,
    pub materials: Vec<String>,
    #[serde(deserialize_with = "deserialize_required_nullable")]
    pub energy_character: Option<String>,
    pub temporal: SfxTemporalIntent,
    pub perspective: String,
    pub space: String,
    pub desired_timbre: Vec<String>,
    pub recognition_cues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxTemporalIntent {
    pub onset: String,
    pub body: String,
    pub tail: String,
    pub target_ms: u32,
    pub r#loop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxDesignConstraints {
    pub forbidden_artifacts: Vec<String>,
    pub speech: SfxSpeechPolicy,
    pub music: SfxMusicPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxSpeechPolicy {
    Forbidden,
    NonverbalOnly,
    Allowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxMusicPolicy {
    Forbidden,
    Allowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxLayerRole {
    Transient,
    Body,
    Detail,
    Tail,
    Bed,
    Motion,
    Mechanism,
    Debris,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxProductionMasteringProfile {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxProductionValidationCode {
    SchemaVersion,
    Identifier,
    Text,
    Collection,
    Duration,
    UseCase,
    HumanReview,
    CandidateBudget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfxProductionValidationError {
    pub code: SfxProductionValidationCode,
    pub field: &'static str,
    pub message: String,
}

impl fmt::Display for SfxProductionValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for SfxProductionValidationError {}

impl SfxProductionIntentV1 {
    /// Validates model-independent SFX design facts before provider admission.
    ///
    /// # Errors
    ///
    /// Returns the first stable field error. Provider-native controls are not
    /// represented by this strict DTO and therefore fail during deserialization.
    pub fn validate(&self) -> Result<(), SfxProductionValidationError> {
        if self.schema_version != SFX_PRODUCTION_SCHEMA_VERSION {
            return Err(validation_error(
                SfxProductionValidationCode::SchemaVersion,
                "schema_version",
                "must equal 1.0.0",
            ));
        }
        validate_id("intent_id", &self.intent_id)?;
        validate_id("event_key", &self.event_key)?;
        validate_text("design.source", &self.design.source, 240)?;
        validate_text("design.action", &self.design.action, 240)?;
        validate_text("design.object", &self.design.object, 240)?;
        validate_text_collection("design.materials", &self.design.materials, 1, 8)?;
        if let Some(energy_character) = &self.design.energy_character {
            validate_text("design.energy_character", energy_character, 240)?;
        }
        validate_text("design.temporal.onset", &self.design.temporal.onset, 240)?;
        validate_text("design.temporal.body", &self.design.temporal.body, 240)?;
        validate_text("design.temporal.tail", &self.design.temporal.tail, 240)?;
        if !(50..=120_000).contains(&self.design.temporal.target_ms) {
            return Err(validation_error(
                SfxProductionValidationCode::Duration,
                "design.temporal.target_ms",
                "must be between 50 and 120000",
            ));
        }
        validate_text("design.perspective", &self.design.perspective, 240)?;
        validate_text("design.space", &self.design.space, 240)?;
        validate_text_collection("design.desired_timbre", &self.design.desired_timbre, 1, 12)?;
        validate_text_collection(
            "design.recognition_cues",
            &self.design.recognition_cues,
            1,
            8,
        )?;
        validate_text_collection(
            "constraints.forbidden_artifacts",
            &self.constraints.forbidden_artifacts,
            1,
            16,
        )?;
        validate_unique("layer_roles", &self.layer_roles, 1, 8)?;
        if self.use_case == SfxUseCase::Loop && !self.design.temporal.r#loop {
            return Err(validation_error(
                SfxProductionValidationCode::UseCase,
                "design.temporal.loop",
                "must be true for loop use_case",
            ));
        }
        if self.use_case != SfxUseCase::Loop && self.design.temporal.r#loop {
            return Err(validation_error(
                SfxProductionValidationCode::UseCase,
                "design.temporal.loop",
                "must be false outside loop use_case",
            ));
        }
        if self.use_case == SfxUseCase::IsolatedLayer && self.layer_roles.len() != 1 {
            return Err(validation_error(
                SfxProductionValidationCode::UseCase,
                "layer_roles",
                "must contain exactly one role for isolated_layer",
            ));
        }
        if self.category == SfxCategory::Ambience
            && !matches!(self.use_case, SfxUseCase::Loop | SfxUseCase::OneShot)
        {
            return Err(validation_error(
                SfxProductionValidationCode::UseCase,
                "use_case",
                "ambience supports only loop or one_shot in v1",
            ));
        }
        if !self.human_review_required {
            return Err(validation_error(
                SfxProductionValidationCode::HumanReview,
                "human_review_required",
                "must remain true",
            ));
        }
        Ok(())
    }
}

impl SfxProductionRequestV1 {
    /// Validates the model-independent public request before provider resolution.
    ///
    /// # Errors
    ///
    /// Returns the first stable field error. Provider-native controls fail earlier during strict
    /// deserialization because they are not fields of this type.
    pub fn validate(&self) -> Result<(), SfxProductionValidationError> {
        if self.schema_version != SFX_PRODUCTION_SCHEMA_VERSION {
            return Err(validation_error(
                SfxProductionValidationCode::SchemaVersion,
                "schema_version",
                "must equal 1.0.0",
            ));
        }
        validate_id("request_id", &self.request_id)?;
        if let Some(workflow_id) = &self.workflow_id {
            validate_id("workflow_id", workflow_id)?;
        }
        if !(SFX_PRODUCTION_MIN_CANDIDATES..=SFX_PRODUCTION_MAX_CANDIDATES)
            .contains(&self.candidate_count)
        {
            return Err(validation_error(
                SfxProductionValidationCode::CandidateBudget,
                "candidate_count",
                format!(
                    "must be between {SFX_PRODUCTION_MIN_CANDIDATES} and {SFX_PRODUCTION_MAX_CANDIDATES}"
                ),
            ));
        }
        self.intent.validate()
    }
}

fn validate_id(field: &'static str, value: &str) -> Result<(), SfxProductionValidationError> {
    let mut chars = value.chars();
    let valid_first = chars
        .next()
        .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit());
    let valid_rest = chars.all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '.' | '_' | '-')
    });
    if value.len() > 128 || !valid_first || !valid_rest {
        return Err(validation_error(
            SfxProductionValidationCode::Identifier,
            field,
            "must be a lowercase safe identifier up to 128 bytes",
        ));
    }
    Ok(())
}

fn validate_text(
    field: &'static str,
    value: &str,
    maximum: usize,
) -> Result<(), SfxProductionValidationError> {
    let trimmed = value.trim();
    let lowercase = value.to_ascii_lowercase();
    let unsafe_path = trimmed.starts_with('/')
        || trimmed.starts_with("\\\\")
        || (trimmed.len() >= 3
            && trimmed.as_bytes()[0].is_ascii_alphabetic()
            && trimmed.as_bytes()[1] == b':'
            && matches!(trimmed.as_bytes()[2], b'/' | b'\\'));
    let unsafe_text = value.chars().any(char::is_control)
        || value
            .chars()
            .any(|character| matches!(character, ';' | '&' | '|' | '`' | '$' | '<' | '>'))
        || lowercase.contains("http://")
        || lowercase.contains("https://")
        || lowercase.contains("../")
        || lowercase.contains("..\\");
    if trimmed.is_empty() || value.chars().count() > maximum || unsafe_path || unsafe_text {
        return Err(validation_error(
            SfxProductionValidationCode::Text,
            field,
            "must be non-empty bounded design text without paths URLs controls or shell metacharacters",
        ));
    }
    Ok(())
}

fn validate_text_collection(
    field: &'static str,
    values: &[String],
    minimum: usize,
    maximum: usize,
) -> Result<(), SfxProductionValidationError> {
    validate_unique(field, values, minimum, maximum)?;
    for value in values {
        validate_text(field, value, 240)?;
    }
    Ok(())
}

fn validate_unique<T>(
    field: &'static str,
    values: &[T],
    minimum: usize,
    maximum: usize,
) -> Result<(), SfxProductionValidationError>
where
    T: Eq + std::hash::Hash,
{
    if values.len() < minimum || values.len() > maximum {
        return Err(validation_error(
            SfxProductionValidationCode::Collection,
            field,
            format!("must contain between {minimum} and {maximum} items"),
        ));
    }
    let unique: HashSet<_> = values.iter().collect();
    if unique.len() != values.len() {
        return Err(validation_error(
            SfxProductionValidationCode::Collection,
            field,
            "must not contain duplicates",
        ));
    }
    Ok(())
}

fn validation_error(
    code: SfxProductionValidationCode,
    field: &'static str,
    message: impl Into<String>,
) -> SfxProductionValidationError {
    SfxProductionValidationError {
        code,
        field,
        message: message.into(),
    }
}

pub(crate) fn deserialize_required_nullable<'de, D, T>(
    deserializer: D,
) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[cfg(test)]
mod tests {
    use super::{SfxProductionIntentV1, SfxProductionValidationCode, SfxUseCase};

    const VALID_FIXTURE: &str =
        include_str!("../../../tests/fixtures/sfx/sfx-production-intent.valid.v1.json");

    #[test]
    fn production_intent_fixture_strictly_round_trips_and_validates() {
        let intent: SfxProductionIntentV1 =
            serde_json::from_str(VALID_FIXTURE).expect("strict fixture");
        intent.validate().expect("semantic fixture");
        let encoded = serde_json::to_value(&intent).expect("serialize");
        let fixture: serde_json::Value =
            serde_json::from_str(VALID_FIXTURE).expect("fixture value");
        assert_eq!(encoded, fixture);
    }

    #[test]
    fn production_intent_rejects_provider_native_controls_during_decode() {
        let mut value: serde_json::Value = serde_json::from_str(VALID_FIXTURE).expect("fixture");
        value["seed"] = serde_json::json!(17);
        assert!(serde_json::from_value::<SfxProductionIntentV1>(value).is_err());

        let mut missing_nullable: serde_json::Value =
            serde_json::from_str(VALID_FIXTURE).expect("fixture");
        missing_nullable["design"]
            .as_object_mut()
            .expect("design object")
            .remove("energy_character");
        assert!(serde_json::from_value::<SfxProductionIntentV1>(missing_nullable).is_err());
    }

    #[test]
    fn production_intent_fails_closed_on_loop_layer_and_human_gate_drift() {
        let valid: SfxProductionIntentV1 = serde_json::from_str(VALID_FIXTURE).expect("fixture");

        let mut loop_drift = valid.clone();
        loop_drift.use_case = SfxUseCase::Loop;
        assert_eq!(
            loop_drift.validate().expect_err("loop drift").code,
            SfxProductionValidationCode::UseCase
        );

        let mut layer_drift = valid.clone();
        layer_drift.use_case = SfxUseCase::IsolatedLayer;
        assert_eq!(
            layer_drift.validate().expect_err("layer drift").field,
            "layer_roles"
        );

        for path in [" /etc/passwd", " C:\\models\\x", " \\\\server\\share"] {
            let mut path_drift = valid.clone();
            path_drift.design.source = path.to_owned();
            assert_eq!(
                path_drift
                    .validate()
                    .expect_err("trimmed absolute path")
                    .code,
                SfxProductionValidationCode::Text
            );
        }

        let mut ungated = valid;
        ungated.human_review_required = false;
        assert_eq!(
            ungated.validate().expect_err("human gate").code,
            SfxProductionValidationCode::HumanReview
        );
    }
}
