use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

/// Product ModelPack identifier for local music generation.
pub const MUSIC_MODEL_PACK_ID: &str = "acestep-1.5-music";
/// Product ModelPack identifier for local sound-effect generation.
pub const SOUND_EFFECTS_MODEL_PACK_ID: &str = "stable-audio-3-small-sfx";

/// The runtime layout that produced a model inventory projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelRuntimeMode {
    /// A checked-out source tree whose legacy local-model adapter is explicitly enabled.
    SourceDevelopment,
    /// A movable software runtime that only accepts external ModelPacks.
    Portable,
}

/// A user-facing generation capability backed by one product ModelPack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelRuntimeCapability {
    Music,
    SoundEffects,
}

impl ModelRuntimeCapability {
    /// Returns the fixed product ModelPack identity for this capability.
    #[must_use]
    pub const fn pack_id(self) -> &'static str {
        match self {
            Self::Music => MUSIC_MODEL_PACK_ID,
            Self::SoundEffects => SOUND_EFFECTS_MODEL_PACK_ID,
        }
    }
}

/// Health classification for one product ModelPack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelPackRuntimeStatus {
    Installed,
    Missing,
    Invalid,
    Incompatible,
}

/// Filesystem-independent projection of one product ModelPack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelPackRuntimeState {
    pub pack_id: String,
    pub display_name: String,
    pub capability: ModelRuntimeCapability,
    pub status: ModelPackRuntimeStatus,
    pub version: Option<String>,
    /// A display-only expected directory. Infrastructure owns path parsing and validation.
    pub expected_directory: String,
    /// A safe, actionable diagnostic that never contains credentials or command arguments.
    pub detail: Option<String>,
}

/// Read-only application projection of the local model runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRuntimeOverview {
    pub mode: ModelRuntimeMode,
    /// A display-only directory string; application code never reads it from the filesystem.
    pub model_pack_directory: String,
    pub music_ready: bool,
    pub sound_effects_ready: bool,
    pub packs: Vec<ModelPackRuntimeState>,
}

impl ModelRuntimeOverview {
    #[must_use]
    pub fn pack(&self, capability: ModelRuntimeCapability) -> Option<&ModelPackRuntimeState> {
        self.packs.iter().find(|pack| pack.capability == capability)
    }
}

/// Stable application error classes used when a generation capability cannot be admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelRuntimeErrorCode {
    #[serde(rename = "MODELPACK_NOT_INSTALLED")]
    ModelPackNotInstalled,
    #[serde(rename = "MODELPACK_INVALID")]
    ModelPackInvalid,
    #[serde(rename = "MODELPACK_INCOMPATIBLE")]
    ModelPackIncompatible,
    #[serde(rename = "MODELPACK_IO_ERROR")]
    ModelPackIoError,
}

impl ModelRuntimeErrorCode {
    #[must_use]
    pub const fn stable_code(self) -> &'static str {
        match self {
            Self::ModelPackNotInstalled => "MODELPACK_NOT_INSTALLED",
            Self::ModelPackInvalid => "MODELPACK_INVALID",
            Self::ModelPackIncompatible => "MODELPACK_INCOMPATIBLE",
            Self::ModelPackIoError => "MODELPACK_IO_ERROR",
        }
    }
}

/// A safe, machine-readable ModelPack admission error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelRuntimeError {
    pub code: ModelRuntimeErrorCode,
    pub pack_id: String,
    pub capability: ModelRuntimeCapability,
    pub guidance: String,
}

impl ModelRuntimeError {
    #[must_use]
    pub fn new(
        code: ModelRuntimeErrorCode,
        pack_id: impl Into<String>,
        capability: ModelRuntimeCapability,
        guidance: impl Into<String>,
    ) -> Self {
        Self {
            code,
            pack_id: pack_id.into(),
            capability,
            guidance: guidance.into(),
        }
    }

    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        self.code.stable_code()
    }
}

impl Display for ModelRuntimeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} for {}: {}",
            self.stable_code(),
            self.pack_id,
            self.guidance
        )
    }
}

impl std::error::Error for ModelRuntimeError {}

/// Read-only application port for model runtime state and generation admission.
pub trait ModelRuntimePort: Send + Sync {
    /// Returns the current local model inventory without creating jobs or launching workers.
    fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError>;

    /// Admits one local generation capability without creating a job or launching a worker.
    ///
    /// Concrete infrastructure ports should override this when they can re-inspect the
    /// requested ModelPack directly. The overview-based default keeps lightweight
    /// application test ports deterministic while preserving the stable error classes.
    fn admit_capability(
        &self,
        capability: ModelRuntimeCapability,
    ) -> Result<(), ModelRuntimeError> {
        let overview = self.get_model_runtime_overview()?;
        let pack = overview.pack(capability).ok_or_else(|| {
            ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackNotInstalled,
                capability.pack_id(),
                capability,
                "the local runtime did not report the required ModelPack",
            )
        })?;
        let guidance = pack
            .detail
            .clone()
            .unwrap_or_else(|| "inspect the configured ModelPack directory".to_owned());
        match pack.status {
            ModelPackRuntimeStatus::Installed => Ok(()),
            ModelPackRuntimeStatus::Missing => Err(ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackNotInstalled,
                pack.pack_id.clone(),
                capability,
                guidance,
            )),
            ModelPackRuntimeStatus::Invalid => Err(ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackInvalid,
                pack.pack_id.clone(),
                capability,
                guidance,
            )),
            ModelPackRuntimeStatus::Incompatible => Err(ModelRuntimeError::new(
                ModelRuntimeErrorCode::ModelPackIncompatible,
                pack.pack_id.clone(),
                capability,
                guidance,
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ModelPackRuntimeState, ModelPackRuntimeStatus, ModelRuntimeCapability, ModelRuntimeError,
        ModelRuntimeErrorCode, ModelRuntimeMode, ModelRuntimeOverview,
    };

    #[test]
    fn overview_projects_capabilities_without_filesystem_types() {
        let overview = ModelRuntimeOverview {
            mode: ModelRuntimeMode::Portable,
            model_pack_directory: "C:/Timbre/modelpacks".to_owned(),
            music_ready: true,
            sound_effects_ready: false,
            packs: vec![ModelPackRuntimeState {
                pack_id: "acestep-1.5-music".to_owned(),
                display_name: "ACE-Step 1.5".to_owned(),
                capability: ModelRuntimeCapability::Music,
                status: ModelPackRuntimeStatus::Installed,
                version: Some("1.0.0".to_owned()),
                expected_directory: "C:/Timbre/modelpacks/acestep-1.5-music".to_owned(),
                detail: None,
            }],
        };

        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::Music)
                .expect("music pack")
                .status,
            ModelPackRuntimeStatus::Installed
        );
        assert!(
            overview
                .pack(ModelRuntimeCapability::SoundEffects)
                .is_none()
        );
    }

    #[test]
    fn model_runtime_errors_keep_stable_codes_and_actionable_context() {
        let error = ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackNotInstalled,
            "acestep-1.5-music",
            ModelRuntimeCapability::Music,
            "place a compatible ModelPack under the configured ModelPack directory",
        );

        assert_eq!(error.stable_code(), "MODELPACK_NOT_INSTALLED");
        assert!(error.to_string().contains("acestep-1.5-music"));
        assert!(
            serde_json::to_string(&error)
                .expect("error JSON")
                .contains("MODELPACK_NOT_INSTALLED")
        );
    }
}
