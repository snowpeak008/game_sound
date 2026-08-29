use std::{
    fmt::{Display, Formatter},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::generation::{GenerationError, MusicGenerationParams};

pub const CONTROLLER_OUTPUT_ROOT_ID: &str = "controller";

const REQUEST_ID_MAX_BYTES: usize = 128;
const WORKFLOW_ID_MAX_BYTES: usize = 128;
const ROOT_ID_MAX_BYTES: usize = 64;
const RELATIVE_OUTPUT_PATH_MAX_CHARS: usize = 512;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArtifactConflictPolicy {
    #[default]
    Fail,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactDeliveryRequest {
    pub root_id: String,
    pub relative_path: String,
    #[serde(default)]
    pub conflict_policy: ArtifactConflictPolicy,
}

impl ArtifactDeliveryRequest {
    /// Validates the untrusted portion of a controller-managed output address.
    ///
    /// # Errors
    ///
    /// Returns a stable invalid-parameter error for an unknown path form.
    pub fn validate(&self) -> Result<(), GenerationError> {
        validate_identifier("delivery.rootId", &self.root_id, ROOT_ID_MAX_BYTES)?;
        validate_relative_wav_path(&self.relative_path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeliveredArtifact {
    pub root_id: String,
    pub relative_path: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobContext {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<ArtifactDeliveryRequest>,
}

impl JobContext {
    /// Validates controller correlation identifiers and the optional delivery request.
    ///
    /// # Errors
    ///
    /// Returns a stable invalid-parameter error for unsafe identifiers or paths.
    pub fn validate(&self) -> Result<(), GenerationError> {
        validate_identifier("requestId", &self.request_id, REQUEST_ID_MAX_BYTES)?;
        if let Some(fingerprint) = &self.payload_fingerprint
            && (fingerprint.len() != 64
                || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()))
        {
            return Err(GenerationError::invalid(
                "payloadFingerprint",
                "must contain exactly 64 hexadecimal characters",
            ));
        }
        if let Some(workflow_id) = &self.workflow_id {
            validate_identifier("workflowId", workflow_id, WORKFLOW_ID_MAX_BYTES)?;
        }
        if let Some(delivery) = &self.delivery {
            delivery.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MusicJobSubmission {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_id: Option<String>,
    pub params: MusicGenerationParams,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<ArtifactDeliveryRequest>,
}

impl MusicJobSubmission {
    /// Validates orchestration metadata and the underlying local music request.
    ///
    /// # Errors
    ///
    /// Returns the first stable validation failure.
    pub fn validate(&self) -> Result<(), GenerationError> {
        self.context().validate()?;
        self.params.validate()
    }

    #[must_use]
    pub fn context(&self) -> JobContext {
        JobContext {
            request_id: self.request_id.clone(),
            payload_fingerprint: self.payload_fingerprint.clone(),
            workflow_id: self.workflow_id.clone(),
            delivery: self.delivery.clone(),
        }
    }
}

/// Boundary used by the application dispatcher to hand a validated internal WAV
/// to a controller-owned output root.
pub trait ArtifactDeliveryPort: Send + Sync {
    /// Copies and commits a generated artifact below a previously registered root.
    ///
    /// # Errors
    ///
    /// Returns a classified path, conflict, I/O, or integrity failure.
    fn deliver(
        &self,
        source_path: &Path,
        request: &ArtifactDeliveryRequest,
        expected_bytes: u64,
        expected_sha256: &str,
    ) -> Result<DeliveredArtifact, ArtifactDeliveryError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtifactDeliveryError {
    InvalidRequest(String),
    UnknownRoot(String),
    Conflict(PathBuf),
    Io(String),
    Integrity(String),
}

impl ArtifactDeliveryError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::InvalidRequest(_) => "ARTIFACT_DELIVERY_INVALID",
            Self::UnknownRoot(_) => "ARTIFACT_DELIVERY_ROOT_UNKNOWN",
            Self::Conflict(_) => "ARTIFACT_DELIVERY_CONFLICT",
            Self::Io(_) => "ARTIFACT_DELIVERY_IO",
            Self::Integrity(_) => "ARTIFACT_DELIVERY_INTEGRITY",
        }
    }
}

impl Display for ArtifactDeliveryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRequest(message) | Self::Io(message) | Self::Integrity(message) => {
                formatter.write_str(message)
            }
            Self::UnknownRoot(root_id) => {
                write!(
                    formatter,
                    "artifact delivery root is not registered: {root_id}"
                )
            }
            Self::Conflict(path) => {
                write!(
                    formatter,
                    "artifact delivery target already exists: {}",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for ArtifactDeliveryError {}

fn validate_identifier(
    field: &'static str,
    value: &str,
    maximum_bytes: usize,
) -> Result<(), GenerationError> {
    if value.is_empty() || value.len() > maximum_bytes {
        return Err(GenerationError::invalid(
            field,
            format!("must contain 1 to {maximum_bytes} bytes"),
        ));
    }
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(GenerationError::invalid(
            field,
            "must contain only ASCII letters, digits, dot, underscore, or hyphen",
        ));
    }
    Ok(())
}

fn validate_relative_wav_path(value: &str) -> Result<(), GenerationError> {
    if value.is_empty() || value.chars().count() > RELATIVE_OUTPUT_PATH_MAX_CHARS {
        return Err(GenerationError::invalid(
            "delivery.relativePath",
            format!("must contain 1 to {RELATIVE_OUTPUT_PATH_MAX_CHARS} characters"),
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(GenerationError::invalid(
            "delivery.relativePath",
            "must not contain control characters",
        ));
    }

    let normalized = value.replace('\\', "/");
    if normalized.starts_with('/')
        || normalized.ends_with('/')
        || normalized.contains(':')
        || normalized
            .chars()
            .any(|character| "<>\"|?*".contains(character))
    {
        return Err(GenerationError::invalid(
            "delivery.relativePath",
            "must be a safe relative WAV path",
        ));
    }

    let components = normalized.split('/').collect::<Vec<_>>();
    if components
        .iter()
        .any(|component| !is_safe_windows_path_component(component))
    {
        return Err(GenerationError::invalid(
            "delivery.relativePath",
            "contains an empty, traversal, or reserved Windows path component",
        ));
    }
    let Some(file_name) = components.last() else {
        return Err(GenerationError::invalid(
            "delivery.relativePath",
            "must name a WAV file",
        ));
    };
    if !file_name.to_ascii_lowercase().ends_with(".wav") {
        return Err(GenerationError::invalid(
            "delivery.relativePath",
            "must end with .wav",
        ));
    }
    Ok(())
}

fn is_safe_windows_path_component(component: &&str) -> bool {
    if component.is_empty() || matches!(*component, "." | "..") || component.ends_with([' ', '.']) {
        return false;
    }
    let stem = component
        .split_once('.')
        .map_or(*component, |(candidate, _)| candidate)
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !is_numbered_device_name(&stem, "COM")
        && !is_numbered_device_name(&stem, "LPT")
}

fn is_numbered_device_name(value: &str, prefix: &str) -> bool {
    value
        .strip_prefix(prefix)
        .is_some_and(|suffix| suffix.len() == 1 && matches!(suffix.as_bytes()[0], b'1'..=b'9'))
}

#[cfg(test)]
mod tests {
    use super::{ArtifactConflictPolicy, ArtifactDeliveryRequest, JobContext, MusicJobSubmission};
    use crate::MusicGenerationParams;

    fn submission(relative_path: &str) -> MusicJobSubmission {
        MusicJobSubmission {
            request_id: "workflow-42-music-01".to_owned(),
            payload_fingerprint: None,
            workflow_id: Some("workflow-42".to_owned()),
            params: MusicGenerationParams {
                prompt: "cinematic ambient score".to_owned(),
                ..MusicGenerationParams::default()
            },
            delivery: Some(ArtifactDeliveryRequest {
                root_id: "controller".to_owned(),
                relative_path: relative_path.to_owned(),
                conflict_policy: ArtifactConflictPolicy::Fail,
            }),
        }
    }

    #[test]
    fn orchestration_submission_accepts_a_safe_relative_wav_path() {
        assert!(submission("audio/background/theme.wav").validate().is_ok());
    }

    #[test]
    fn orchestration_submission_rejects_path_escape_and_windows_devices() {
        for path in [
            "../outside.wav",
            "C:/outside.wav",
            "\\\\server\\share.wav",
            "audio/CON.wav",
            "audio/not-wave.mp3",
        ] {
            assert!(
                submission(path).validate().is_err(),
                "path should fail: {path}"
            );
        }
    }

    #[test]
    fn correlation_identifiers_are_restricted_to_stable_ascii_tokens() {
        let context = JobContext {
            request_id: "workflow/unsafe".to_owned(),
            payload_fingerprint: None,
            workflow_id: None,
            delivery: None,
        };
        assert!(context.validate().is_err());
    }
}
