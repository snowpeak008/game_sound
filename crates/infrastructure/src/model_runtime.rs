//! Runtime-only ModelPack discovery, inspection, and engine path resolution.
//!
//! This module deliberately has no job, worker-launch, IPC, or UI dependency.
//! It turns a trusted local directory layout into application model-runtime
//! state, and re-inspects an unpacked pack on every resolution request.

use std::{
    cmp::Ordering,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, de::Error as _};
use timbre_application::{
    MUSIC_MODEL_PACK_ID, ModelPackRuntimeState, ModelPackRuntimeStatus, ModelRuntimeCapability,
    ModelRuntimeError, ModelRuntimeErrorCode, ModelRuntimeMode, ModelRuntimeOverview,
    ModelRuntimePort, SOUND_EFFECTS_MODEL_PACK_ID,
};

use crate::{
    model_pack::{
        ModelPackDirectoryInspectionErrorKind, ModelPackLimits, ModelPackTrustCatalog,
        TIMBRE_RUNTIME_BINDING_NAME, VerifiedModelPackDirectory, inspect_unpacked_model_pack,
    },
    runtime::RuntimePaths,
    worker_protocol::WORKER_PROTOCOL_VERSION,
};

const APPLICATION_VERSION: &str = env!("CARGO_PKG_VERSION");
const SOURCE_DEVELOPMENT_LEGACY_VERSION: &str = "source-development-legacy";

#[derive(Debug, Clone, Copy)]
struct ProductModelPackSpec {
    pack_id: &'static str,
    display_name: &'static str,
    capability: ModelRuntimeCapability,
    allowed_engines: &'static [&'static str],
    task: &'static str,
    requires_source_root: bool,
}

const MUSIC_PACK: ProductModelPackSpec = ProductModelPackSpec {
    pack_id: MUSIC_MODEL_PACK_ID,
    display_name: "ACE-Step 1.5 music",
    capability: ModelRuntimeCapability::Music,
    allowed_engines: &["acestep-1.5"],
    task: "music",
    requires_source_root: true,
};

const SOUND_EFFECTS_PACK: ProductModelPackSpec = ProductModelPackSpec {
    pack_id: SOUND_EFFECTS_MODEL_PACK_ID,
    display_name: "Timbre sound-effect provider",
    capability: ModelRuntimeCapability::SoundEffects,
    allowed_engines: &["stable-audio-3", "moss-soundeffect-v2"],
    task: "sfx",
    requires_source_root: false,
};

/// Where a verified engine runtime came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelRuntimeResolutionSource {
    ExternalModelPack,
    SourceDevelopmentLegacy,
}

/// Verified local paths needed to launch one model-specific worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRuntimeResolution {
    pub pack_id: String,
    pub version: String,
    /// Strict engine discriminator from the verified runtime binding.
    pub engine: String,
    /// Strict private model identity within one provider engine. Stable Audio 3 requires this
    /// discriminator so hot swapping never relies on a path or version-name heuristic.
    pub model_variant: Option<String>,
    /// Path-free identity of the externally verified ModelPack closure. `None` denotes an
    /// explicit source-development legacy adapter and must not be projected as portable route
    /// component evidence.
    pub verified_pack_manifest_sha256: Option<String>,
    pub capability: ModelRuntimeCapability,
    pub mode: ModelRuntimeMode,
    pub source: ModelRuntimeResolutionSource,
    pub python_executable: PathBuf,
    pub worker_entrypoint: PathBuf,
    pub source_root: Option<PathBuf>,
    pub model_root: PathBuf,
}

/// Infrastructure-only resolver used by the worker engine immediately before
/// launching a model-specific process. Each resolution re-inspects the local
/// ModelPack rather than trusting an earlier admission snapshot.
pub trait ModelRuntimeResolver: Send + Sync {
    /// Resolves the verified ACE-Step runtime for one music job.
    fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError>;

    /// Resolves the selected verified local provider runtime for one sound-effect job.
    fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError>;
}

/// Read-only inspector for product ModelPacks and explicit source-development
/// legacy paths.
#[derive(Debug, Clone)]
pub struct ModelRuntimeInspector {
    runtime_paths: RuntimePaths,
    trust_catalog: ModelPackTrustCatalog,
    limits: ModelPackLimits,
}

impl ModelRuntimeInspector {
    #[must_use]
    pub fn new(runtime_paths: RuntimePaths, trust_catalog: ModelPackTrustCatalog) -> Self {
        Self {
            runtime_paths,
            trust_catalog,
            limits: ModelPackLimits::default(),
        }
    }

    #[must_use]
    pub fn with_limits(mut self, limits: ModelPackLimits) -> Self {
        self.limits = limits;
        self
    }

    #[must_use]
    pub fn runtime_paths(&self) -> &RuntimePaths {
        &self.runtime_paths
    }

    /// Returns the stable application projection for both product capabilities.
    ///
    /// # Errors
    ///
    /// Returns `MODELPACK_IO_ERROR` only for an unreadable inventory root. Pack
    /// integrity and compatibility failures are projected as pack state.
    pub fn overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
        // The inventory root is shared by both product capabilities. Check it
        // once before evaluating either pack so a root-level access failure is
        // still a top-level I/O error rather than an invented per-pack state.
        self.ensure_inventory_root_accessible(MUSIC_PACK)?;
        let music = self.assess(MUSIC_PACK);
        let sound_effects = self.assess(SOUND_EFFECTS_PACK);
        Ok(self.overview_from_assessments(music, sound_effects))
    }

    fn overview_from_assessments(
        &self,
        music: PackAssessment,
        sound_effects: PackAssessment,
    ) -> ModelRuntimeOverview {
        let music_ready = matches!(music, PackAssessment::Ready(_));
        let sound_effects_ready = matches!(sound_effects, PackAssessment::Ready(_));

        ModelRuntimeOverview {
            mode: self.runtime_paths.mode(),
            model_pack_directory: self
                .runtime_paths
                .model_pack_directory()
                .display()
                .to_string(),
            music_ready,
            sound_effects_ready,
            packs: vec![
                self.state_for(MUSIC_PACK, music),
                self.state_for(SOUND_EFFECTS_PACK, sound_effects),
            ],
        }
    }

    /// Re-inspects and resolves the music runtime just before a worker uses it.
    ///
    /// # Errors
    ///
    /// Returns a stable ModelPack error when the local music runtime is absent,
    /// invalid, incompatible, or unreadable.
    pub fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        self.resolve(MUSIC_PACK)
    }

    /// Re-inspects and resolves the sound-effect runtime just before a worker uses it.
    ///
    /// # Errors
    ///
    /// Returns a stable ModelPack error when the local sound-effect runtime is
    /// absent, invalid, incompatible, or unreadable.
    pub fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        self.resolve(SOUND_EFFECTS_PACK)
    }

    fn resolve(
        &self,
        specification: ProductModelPackSpec,
    ) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        self.ensure_inventory_root_accessible(specification)?;
        match self.assess(specification) {
            PackAssessment::Ready(resolution) => Ok(resolution),
            assessment => Err(self.error_for(specification, assessment)),
        }
    }

    fn assess(&self, specification: ProductModelPackSpec) -> PackAssessment {
        let external = self.assess_external(specification);
        if matches!(external, PackAssessment::Missing)
            && self.runtime_paths.mode() == ModelRuntimeMode::SourceDevelopment
        {
            return source_development_legacy_resolution(&self.runtime_paths, specification)
                .map_or(PackAssessment::Missing, PackAssessment::Ready);
        }
        external
    }

    fn assess_external(&self, specification: ProductModelPackSpec) -> PackAssessment {
        let model_pack_root = self.runtime_paths.model_pack_directory();
        let pack_id_directory = model_pack_root.join(specification.pack_id);
        let metadata = match fs::symlink_metadata(&pack_id_directory) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return PackAssessment::Missing;
            }
            Err(_) => {
                return PackAssessment::Unreadable(
                    "the ModelPack identity directory cannot be inspected".to_owned(),
                );
            }
        };
        if metadata_is_link_or_reparse(&metadata) || !metadata.is_dir() {
            return PackAssessment::Invalid(
                "the ModelPack identity directory must be a normal directory".to_owned(),
            );
        }
        let canonical_pack_id_directory = match fs::canonicalize(&pack_id_directory) {
            Ok(path) if path.starts_with(model_pack_root) => path,
            Ok(_) => {
                return PackAssessment::Invalid(
                    "the ModelPack identity directory escapes the configured root".to_owned(),
                );
            }
            Err(_) => {
                return PackAssessment::Unreadable(
                    "the ModelPack identity directory cannot be canonicalized".to_owned(),
                );
            }
        };

        let directory_entries = match fs::read_dir(&canonical_pack_id_directory) {
            Ok(entries) => entries,
            Err(_) => {
                return PackAssessment::Unreadable(
                    "the ModelPack version directory cannot be enumerated".to_owned(),
                );
            }
        };
        // Count every identity-directory entry before filtering or inspecting it.
        // In particular, files, links, and unsafe names consume the same bounded
        // budget as valid version directories.
        let mut entries = Vec::with_capacity(self.limits.max_versions.min(64));
        for entry in directory_entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    return PackAssessment::Unreadable(
                        "a ModelPack version directory entry cannot be read".to_owned(),
                    );
                }
            };
            if entries.len() >= self.limits.max_versions {
                return PackAssessment::Invalid(
                    "the ModelPack identity directory exceeds the version-entry budget".to_owned(),
                );
            }
            entries.push(entry);
        }
        entries.sort_by_key(fs::DirEntry::file_name);
        let mut valid = Vec::new();
        let mut incompatible = None;
        let mut invalid = None;
        let has_version_entry = !entries.is_empty();
        for entry in entries {
            let version = match entry.file_name().into_string() {
                Ok(version) if is_safe_pack_component(&version) => version,
                _ => {
                    record_first_diagnostic(
                        &mut invalid,
                        "the ModelPack directory contains an unsafe version name",
                    );
                    continue;
                }
            };
            let candidate = entry.path();
            let candidate_metadata = match fs::symlink_metadata(&candidate) {
                Ok(metadata) => metadata,
                Err(_) => {
                    return PackAssessment::Unreadable(format!(
                        "ModelPack version {version} cannot be inspected"
                    ));
                }
            };
            if metadata_is_link_or_reparse(&candidate_metadata) || !candidate_metadata.is_dir() {
                record_first_diagnostic(
                    &mut invalid,
                    format!("ModelPack version {version} is not a normal directory"),
                );
                continue;
            }
            let canonical_candidate = match fs::canonicalize(&candidate) {
                Ok(path) if path.starts_with(&canonical_pack_id_directory) => path,
                Ok(_) => {
                    record_first_diagnostic(
                        &mut invalid,
                        format!("ModelPack version {version} escapes its identity directory"),
                    );
                    continue;
                }
                Err(_) => {
                    return PackAssessment::Unreadable(format!(
                        "ModelPack version {version} cannot be canonicalized"
                    ));
                }
            };

            match inspect_unpacked_model_pack(
                &canonical_candidate,
                specification.pack_id,
                &version,
                &self.trust_catalog,
                self.limits,
            ) {
                Ok(pack) => {
                    match parse_runtime_binding(pack, specification, self.runtime_paths.mode()) {
                        Ok(resolution) => valid.push(resolution),
                        Err(BindingFailure::Invalid(detail)) => {
                            record_first_diagnostic(&mut invalid, detail);
                        }
                        Err(BindingFailure::Incompatible(detail)) => {
                            record_first_diagnostic(&mut incompatible, detail);
                        }
                    }
                }
                Err(error) => match error.kind() {
                    ModelPackDirectoryInspectionErrorKind::Invalid => {
                        record_first_diagnostic(&mut invalid, error.detail());
                    }
                    ModelPackDirectoryInspectionErrorKind::Io => {
                        return PackAssessment::Unreadable(
                            "a local ModelPack file cannot be read".to_owned(),
                        );
                    }
                },
            }
        }

        if let Some(resolution) = select_highest_compatible_resolution(valid) {
            return PackAssessment::Ready(resolution);
        }
        if !has_version_entry {
            return PackAssessment::Invalid(
                "the ModelPack identity directory contains no versioned pack".to_owned(),
            );
        }
        if let Some(detail) = invalid {
            return PackAssessment::Invalid(detail);
        }
        if let Some(detail) = incompatible {
            return PackAssessment::Incompatible(detail);
        }
        PackAssessment::Missing
    }

    /// Makes a minimal, finite read-only check of the shared inventory root.
    /// Per-pack failures are intentionally assessed later so that one damaged
    /// capability does not hide another ready capability from an overview.
    fn ensure_inventory_root_accessible(
        &self,
        specification: ProductModelPackSpec,
    ) -> Result<(), ModelRuntimeError> {
        let root = self.runtime_paths.model_pack_directory();
        let metadata =
            fs::symlink_metadata(root).map_err(|_| self.inventory_root_io_error(specification))?;
        if metadata_is_link_or_reparse(&metadata) || !metadata.is_dir() {
            return Err(self.inventory_root_io_error(specification));
        }
        let mut entries =
            fs::read_dir(root).map_err(|_| self.inventory_root_io_error(specification))?;
        if let Some(entry) = entries.next() {
            entry.map_err(|_| self.inventory_root_io_error(specification))?;
        }
        Ok(())
    }

    fn state_for(
        &self,
        specification: ProductModelPackSpec,
        assessment: PackAssessment,
    ) -> ModelPackRuntimeState {
        let expected_directory = self
            .runtime_paths
            .model_pack_directory()
            .join(specification.pack_id)
            .display()
            .to_string();
        match assessment {
            PackAssessment::Ready(resolution) => ModelPackRuntimeState {
                pack_id: specification.pack_id.to_owned(),
                display_name: specification.display_name.to_owned(),
                capability: specification.capability,
                status: ModelPackRuntimeStatus::Installed,
                version: Some(resolution.version),
                expected_directory,
                detail: Some(match resolution.source {
                    ModelRuntimeResolutionSource::ExternalModelPack => {
                        "verified external ModelPack is ready".to_owned()
                    }
                    ModelRuntimeResolutionSource::SourceDevelopmentLegacy => {
                        "using the explicit source-development legacy adapter".to_owned()
                    }
                }),
            },
            PackAssessment::Missing => ModelPackRuntimeState {
                pack_id: specification.pack_id.to_owned(),
                display_name: specification.display_name.to_owned(),
                capability: specification.capability,
                status: ModelPackRuntimeStatus::Missing,
                version: None,
                expected_directory,
                detail: Some("unpack a compatible ModelPack into this directory".to_owned()),
            },
            PackAssessment::Invalid(detail) => ModelPackRuntimeState {
                pack_id: specification.pack_id.to_owned(),
                display_name: specification.display_name.to_owned(),
                capability: specification.capability,
                status: ModelPackRuntimeStatus::Invalid,
                version: None,
                expected_directory,
                detail: Some(detail),
            },
            PackAssessment::Incompatible(detail) => ModelPackRuntimeState {
                pack_id: specification.pack_id.to_owned(),
                display_name: specification.display_name.to_owned(),
                capability: specification.capability,
                status: ModelPackRuntimeStatus::Incompatible,
                version: None,
                expected_directory,
                detail: Some(detail),
            },
            PackAssessment::Unreadable(detail) => ModelPackRuntimeState {
                pack_id: specification.pack_id.to_owned(),
                display_name: specification.display_name.to_owned(),
                capability: specification.capability,
                // The public DTO intentionally has no I/O-specific status.
                // Keep the damaged capability fail-closed without changing the
                // frozen desktop/MCP status enum.
                status: ModelPackRuntimeStatus::Invalid,
                version: None,
                expected_directory,
                detail: Some(format!(
                    "the local ModelPack cannot be read: {detail}; check access and replace the pack if needed"
                )),
            },
        }
    }

    fn error_for(
        &self,
        specification: ProductModelPackSpec,
        assessment: PackAssessment,
    ) -> ModelRuntimeError {
        let (code, guidance) = match assessment {
            PackAssessment::Missing => (
                ModelRuntimeErrorCode::ModelPackNotInstalled,
                format!(
                    "unpack a compatible {} ModelPack under {}",
                    specification.display_name,
                    self.runtime_paths
                        .model_pack_directory()
                        .join(specification.pack_id)
                        .display()
                ),
            ),
            PackAssessment::Invalid(detail) => (
                ModelRuntimeErrorCode::ModelPackInvalid,
                format!("repair or replace the local ModelPack: {detail}"),
            ),
            PackAssessment::Incompatible(detail) => (
                ModelRuntimeErrorCode::ModelPackIncompatible,
                format!("install a compatible ModelPack version: {detail}"),
            ),
            PackAssessment::Unreadable(detail) => (
                ModelRuntimeErrorCode::ModelPackIoError,
                format!(
                    "check local ModelPack access and replace the pack if it remains unreadable: {detail}"
                ),
            ),
            PackAssessment::Ready(_) => unreachable!("ready ModelPack does not produce an error"),
        };
        ModelRuntimeError::new(
            code,
            specification.pack_id,
            specification.capability,
            guidance,
        )
    }

    fn inventory_root_io_error(&self, specification: ProductModelPackSpec) -> ModelRuntimeError {
        ModelRuntimeError::new(
            ModelRuntimeErrorCode::ModelPackIoError,
            specification.pack_id,
            specification.capability,
            "check access to the configured ModelPack inventory directory",
        )
    }
}

impl ModelRuntimePort for ModelRuntimeInspector {
    fn get_model_runtime_overview(&self) -> Result<ModelRuntimeOverview, ModelRuntimeError> {
        self.overview()
    }

    fn admit_capability(
        &self,
        capability: ModelRuntimeCapability,
    ) -> Result<(), ModelRuntimeError> {
        match capability {
            ModelRuntimeCapability::Music => self.resolve_music().map(|_| ()),
            ModelRuntimeCapability::SoundEffects => self.resolve_sound_effects().map(|_| ()),
        }
    }
}

impl ModelRuntimeResolver for ModelRuntimeInspector {
    fn resolve_music(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        ModelRuntimeInspector::resolve_music(self)
    }

    fn resolve_sound_effects(&self) -> Result<ModelRuntimeResolution, ModelRuntimeError> {
        ModelRuntimeInspector::resolve_sound_effects(self)
    }
}

#[derive(Debug)]
enum PackAssessment {
    Ready(ModelRuntimeResolution),
    Missing,
    Invalid(String),
    Incompatible(String),
    /// A capability-specific filesystem failure. The overview projects this as
    /// `invalid`, while admission and per-job resolution retain the I/O code.
    Unreadable(String),
}

fn record_first_diagnostic(slot: &mut Option<String>, detail: impl Into<String>) {
    if slot.is_none() {
        *slot = Some(detail.into());
    }
}

#[derive(Debug)]
enum BindingFailure {
    Invalid(String),
    Incompatible(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimbreRuntimeBinding {
    schema_version: JsonNumericValue,
    pack_id: String,
    pack_version: String,
    engine: String,
    #[serde(default)]
    model_variant: Option<String>,
    worker_protocol_version: JsonNumericValue,
    runtime_version: String,
    application_version: ApplicationVersionRange,
    python_executable: String,
    worker_entrypoint: String,
    #[serde(default)]
    source_root: SourceRootField,
    model_root: String,
}

/// JSON Schema `const: 1` compares JSON numbers by numeric value, so the
/// binding parser must accept `1`, `1.0`, and `1e0` alike. It deliberately
/// rejects every non-numeric value and every numeric value other than one.
#[derive(Debug, Clone, Copy)]
struct JsonNumericValue {
    is_one: bool,
}

impl JsonNumericValue {
    const fn is_one(&self) -> bool {
        self.is_one
    }
}

impl<'de> Deserialize<'de> for JsonNumericValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::Number(number) => Ok(Self {
                is_one: json_number_is_one(&number),
            }),
            _ => Err(D::Error::custom("must be a JSON number")),
        }
    }
}

fn json_number_is_one(number: &serde_json::Number) -> bool {
    number.as_u64() == Some(1)
        || number.as_i64() == Some(1)
        || number.as_f64().is_some_and(|value| value == 1.0)
}

/// Distinguishes an omitted `source_root` from an explicit JSON `null`.
/// Omission is evaluated by the engine-specific business rule below; null is
/// rejected by strict deserialization because it is not a relative path.
#[derive(Debug, Default)]
enum SourceRootField {
    #[default]
    Missing,
    Present(String),
}

impl<'de> Deserialize<'de> for SourceRootField {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::Present)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplicationVersionRange {
    minimum_inclusive: String,
    maximum_exclusive: String,
}

fn parse_runtime_binding(
    pack: VerifiedModelPackDirectory,
    specification: ProductModelPackSpec,
    mode: ModelRuntimeMode,
) -> Result<ModelRuntimeResolution, BindingFailure> {
    let binding = parse_timbre_runtime_binding(&pack.runtime_binding_bytes)?;
    if !binding.schema_version.is_one() {
        return Err(BindingFailure::Invalid(
            "Timbre runtime binding schema version is unsupported".to_owned(),
        ));
    }
    validate_runtime_version(&binding.runtime_version)?;
    if !is_safe_pack_component(&binding.pack_version) {
        return Err(BindingFailure::Invalid(
            "Timbre runtime binding pack version is not a safe directory component".to_owned(),
        ));
    }
    if binding.pack_id != pack.pack_id || binding.pack_version != pack.version {
        return Err(BindingFailure::Invalid(
            "Timbre runtime binding identity does not match its ModelPack".to_owned(),
        ));
    }
    if !specification
        .allowed_engines
        .contains(&binding.engine.as_str())
    {
        return Err(BindingFailure::Incompatible(format!(
            "binding engine {} does not provide {}",
            binding.engine, specification.display_name
        )));
    }
    match (binding.engine.as_str(), binding.model_variant.as_deref()) {
        ("stable-audio-3", Some("small-sfx" | "medium")) => {}
        ("stable-audio-3", _) => {
            return Err(BindingFailure::Invalid(
                "Stable Audio 3 runtime binding requires model_variant small-sfx or medium"
                    .to_owned(),
            ));
        }
        (_, None) => {}
        (_, Some(_)) => {
            return Err(BindingFailure::Invalid(
                "model_variant is only valid for Stable Audio 3 runtime bindings".to_owned(),
            ));
        }
    }
    let expected_runtime_kind = match binding.engine.as_str() {
        "moss-soundeffect-v2" => "python-3.12-worker",
        _ => "python-3.11-worker",
    };
    if pack.runtime_kind != expected_runtime_kind {
        return Err(BindingFailure::Incompatible(format!(
            "ModelPack runtime kind {} does not match engine {}",
            pack.runtime_kind, binding.engine
        )));
    }
    if !binding.worker_protocol_version.is_one()
        || u16::try_from(pack.worker_protocol_version).unwrap_or(u16::MAX)
            != WORKER_PROTOCOL_VERSION
    {
        return Err(BindingFailure::Incompatible(
            "worker protocol version is incompatible with this Timbre runtime".to_owned(),
        ));
    }
    if binding.runtime_version != pack.runtime_version {
        return Err(BindingFailure::Incompatible(
            "binding runtime version does not match the ModelPack manifest".to_owned(),
        ));
    }
    if binding.worker_entrypoint != pack.runtime_entrypoint {
        return Err(BindingFailure::Invalid(
            "binding worker entrypoint does not match the ModelPack manifest".to_owned(),
        ));
    }
    if !pack.tasks.contains(specification.task) {
        return Err(BindingFailure::Incompatible(format!(
            "ModelPack does not declare the {} task capability",
            specification.task
        )));
    }
    validate_application_version_range(&binding.application_version)?;
    ensure_declared_file(&pack, TIMBRE_RUNTIME_BINDING_NAME, "runtime")?;
    let python_executable = resolve_declared_file(&pack, &binding.python_executable, "runtime")?;
    let worker_entrypoint =
        resolve_declared_file(&pack, &binding.worker_entrypoint, "worker-entrypoint")?;
    let model_root = resolve_declared_directory(&pack, &binding.model_root, Some("model"))?;
    let source_root = match (specification.requires_source_root, binding.source_root) {
        (true, SourceRootField::Present(path)) => {
            Some(resolve_declared_directory(&pack, &path, Some("runtime"))?)
        }
        (true, SourceRootField::Missing) => {
            return Err(BindingFailure::Invalid(
                "music runtime binding is missing source_root".to_owned(),
            ));
        }
        (false, SourceRootField::Present(_)) => {
            return Err(BindingFailure::Invalid(
                "sound-effect runtime binding must not declare source_root".to_owned(),
            ));
        }
        (false, SourceRootField::Missing) => None,
    };

    Ok(ModelRuntimeResolution {
        pack_id: pack.pack_id,
        version: pack.version,
        engine: binding.engine,
        model_variant: binding.model_variant,
        verified_pack_manifest_sha256: Some(pack.manifest_sha256),
        capability: specification.capability,
        mode,
        source: ModelRuntimeResolutionSource::ExternalModelPack,
        python_executable,
        worker_entrypoint,
        source_root,
        model_root,
    })
}

fn parse_timbre_runtime_binding(bytes: &[u8]) -> Result<TimbreRuntimeBinding, BindingFailure> {
    serde_json::from_slice(bytes).map_err(|error| {
        BindingFailure::Invalid(format!("invalid Timbre runtime binding: {error}"))
    })
}

fn validate_runtime_version(value: &str) -> Result<(), BindingFailure> {
    let length = value.chars().count();
    if !(1..=128).contains(&length) || value.chars().any(char::is_control) {
        return Err(BindingFailure::Invalid(
            "binding runtime version must contain 1 through 128 non-control characters".to_owned(),
        ));
    }
    Ok(())
}

fn validate_application_version_range(
    range: &ApplicationVersionRange,
) -> Result<(), BindingFailure> {
    let minimum = parse_semantic_version(&range.minimum_inclusive).ok_or_else(|| {
        BindingFailure::Invalid(
            "binding minimum application version is not semantic version x.y.z".to_owned(),
        )
    })?;
    let maximum = parse_semantic_version(&range.maximum_exclusive).ok_or_else(|| {
        BindingFailure::Invalid(
            "binding maximum application version is not semantic version x.y.z".to_owned(),
        )
    })?;
    if minimum >= maximum {
        return Err(BindingFailure::Invalid(
            "binding application version range is empty or reversed".to_owned(),
        ));
    }
    let current = parse_semantic_version(APPLICATION_VERSION).ok_or_else(|| {
        BindingFailure::Invalid(
            "Timbre application version is not semantic version x.y.z".to_owned(),
        )
    })?;
    if current < minimum || current >= maximum {
        return Err(BindingFailure::Incompatible(format!(
            "Timbre {APPLICATION_VERSION} is outside {}..{}",
            range.minimum_inclusive, range.maximum_exclusive
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticVersion {
    major: u64,
    minor: u64,
    patch: u64,
}

fn parse_semantic_version(value: &str) -> Option<SemanticVersion> {
    let mut components = value.split('.');
    let major = parse_semantic_version_component(components.next()?)?;
    let minor = parse_semantic_version_component(components.next()?)?;
    let patch = parse_semantic_version_component(components.next()?)?;
    if components.next().is_some() {
        return None;
    }
    Some(SemanticVersion {
        major,
        minor,
        patch,
    })
}

fn parse_semantic_version_component(component: &str) -> Option<u64> {
    let bytes = component.as_bytes();
    if !(1..=19).contains(&bytes.len()) || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    component.parse().ok()
}

fn ensure_declared_file(
    pack: &VerifiedModelPackDirectory,
    path: &str,
    required_role: &str,
) -> Result<(), BindingFailure> {
    let Some(file) = pack.declared_files.get(path) else {
        return Err(BindingFailure::Invalid(
            "Timbre runtime binding references a file not declared by the ModelPack manifest"
                .to_owned(),
        ));
    };
    if file.role != required_role {
        return Err(BindingFailure::Invalid(
            "Timbre runtime binding references a ModelPack file with the wrong role".to_owned(),
        ));
    }
    Ok(())
}

fn resolve_declared_file(
    pack: &VerifiedModelPackDirectory,
    path: &str,
    required_role: &str,
) -> Result<PathBuf, BindingFailure> {
    validate_binding_relative_path(path)?;
    ensure_declared_file(pack, path, required_role)?;
    resolve_pack_path(&pack.root, path, false)
}

fn resolve_declared_directory(
    pack: &VerifiedModelPackDirectory,
    path: &str,
    required_descendant_role: Option<&str>,
) -> Result<PathBuf, BindingFailure> {
    validate_binding_relative_path(path)?;
    let prefix = format!("{path}/");
    let has_declared_descendant = pack.declared_files.iter().any(|(declared_path, file)| {
        declared_path.starts_with(&prefix)
            && required_descendant_role.is_none_or(|role| file.role == role)
    });
    if !has_declared_descendant {
        return Err(BindingFailure::Invalid(
            "Timbre runtime binding directory has no required declared payload".to_owned(),
        ));
    }
    resolve_pack_path(&pack.root, path, true)
}

fn resolve_pack_path(
    pack_root: &Path,
    relative: &str,
    expect_directory: bool,
) -> Result<PathBuf, BindingFailure> {
    let mut path = pack_root.to_owned();
    for component in relative.split('/') {
        path.push(component);
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            BindingFailure::Invalid(format!(
                "binding path does not exist or cannot be inspected: {error}"
            ))
        })?;
        if metadata_is_link_or_reparse(&metadata) {
            return Err(BindingFailure::Invalid(
                "binding path crosses a symbolic link or reparse point".to_owned(),
            ));
        }
    }
    let canonical = fs::canonicalize(&path).map_err(|error| {
        BindingFailure::Invalid(format!("binding path cannot be canonicalized: {error}"))
    })?;
    if !canonical.starts_with(pack_root) {
        return Err(BindingFailure::Invalid(
            "binding path resolves outside the canonical ModelPack root".to_owned(),
        ));
    }
    let metadata = fs::metadata(&canonical).map_err(|error| {
        BindingFailure::Invalid(format!("binding path cannot be read: {error}"))
    })?;
    if expect_directory != metadata.is_dir() {
        return Err(BindingFailure::Invalid(
            "binding path has an unexpected filesystem type".to_owned(),
        ));
    }
    Ok(canonical)
}

fn validate_binding_relative_path(path: &str) -> Result<(), BindingFailure> {
    if path.is_empty()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.contains('\\')
        || path.contains(':')
        || path.chars().any(char::is_control)
    {
        return Err(BindingFailure::Invalid(
            "binding path must be a safe relative path".to_owned(),
        ));
    }
    for component in path.split('/') {
        if component.is_empty()
            || matches!(component, "." | "..")
            || component.ends_with(' ')
            || component.ends_with('.')
            || is_windows_device_name(component)
        {
            return Err(BindingFailure::Invalid(
                "binding path contains an unsafe component".to_owned(),
            ));
        }
    }
    Ok(())
}

fn is_windows_device_name(component: &str) -> bool {
    let base = component
        .split_once('.')
        .map_or(component, |(prefix, _)| prefix)
        .to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && matches!(base.as_bytes()[3], b'1'..=b'9'))
}

fn select_highest_compatible_resolution(
    mut resolutions: Vec<ModelRuntimeResolution>,
) -> Option<ModelRuntimeResolution> {
    resolutions.sort_by(|left, right| compare_pack_versions(&left.version, &right.version));
    resolutions.pop()
}

fn compare_pack_versions(left: &str, right: &str) -> Ordering {
    match (parse_semantic_version(left), parse_semantic_version(right)) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Greater,
        (None, Some(_)) => Ordering::Less,
        (None, None) => left.cmp(right),
    }
}

fn source_development_legacy_resolution(
    runtime_paths: &RuntimePaths,
    specification: ProductModelPackSpec,
) -> Option<ModelRuntimeResolution> {
    let root = runtime_paths.repository_root();
    let (python_executable, worker_entrypoint, source_root, model_root) = match specification
        .capability
    {
        ModelRuntimeCapability::Music => (
            root.join("offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe"),
            root.join("workers/music/worker.py"),
            Some(root.join("offline-cache/ACE-Step-1.5-v0.1.8")),
            root.join("offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22"),
        ),
        ModelRuntimeCapability::SoundEffects => (
            root.join("offline-cache/staging/stable-audio-3-runtime/.venv/Scripts/python.exe"),
            root.join("workers/sfx/worker.py"),
            None,
            root.join("offline-cache/staging/stable-audio-3-small-sfx"),
        ),
    };
    if !python_executable.is_file()
        || !worker_entrypoint.is_file()
        || !model_root.is_dir()
        || source_root.as_ref().is_some_and(|path| !path.is_dir())
    {
        return None;
    }
    Some(ModelRuntimeResolution {
        pack_id: specification.pack_id.to_owned(),
        version: SOURCE_DEVELOPMENT_LEGACY_VERSION.to_owned(),
        engine: specification.allowed_engines[0].to_owned(),
        model_variant: (specification.capability == ModelRuntimeCapability::SoundEffects)
            .then(|| "small-sfx".to_owned()),
        verified_pack_manifest_sha256: None,
        capability: specification.capability,
        mode: ModelRuntimeMode::SourceDevelopment,
        source: ModelRuntimeResolutionSource::SourceDevelopmentLegacy,
        python_executable,
        worker_entrypoint,
        source_root,
        model_root,
    })
}

fn is_safe_pack_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && !value.ends_with('.')
        && !value.ends_with(' ')
        && !is_windows_device_name(value)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn metadata_is_link_or_reparse(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        fs,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use timbre_application::{
        MUSIC_MODEL_PACK_ID, ModelPackRuntimeStatus, ModelRuntimeCapability, ModelRuntimeErrorCode,
        ModelRuntimeMode, SOUND_EFFECTS_MODEL_PACK_ID,
    };

    use super::{
        MUSIC_PACK, ModelRuntimeInspector, ModelRuntimeResolutionSource, PackAssessment,
        SOUND_EFFECTS_PACK, compare_pack_versions, is_safe_pack_component, parse_semantic_version,
        select_highest_compatible_resolution, validate_binding_relative_path,
    };
    use crate::{
        model_pack::{ModelPackLimits, ModelPackTrustCatalog},
        runtime::RuntimePaths,
    };

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn empty_portable_model_pack_root_reports_two_missing_states() {
        let fixture = FixtureRoot::new("empty");
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), BTreeMap::new());

        let overview = inspector.overview().expect("empty portable overview");

        assert_eq!(overview.mode, ModelRuntimeMode::Portable);
        assert!(!overview.music_ready);
        assert!(!overview.sound_effects_ready);
        assert_eq!(overview.packs.len(), 2);
        assert!(
            overview
                .packs
                .iter()
                .all(|pack| pack.status == ModelPackRuntimeStatus::Missing)
        );
    }

    #[test]
    fn directory_without_control_files_is_invalid_not_installed() {
        let fixture = FixtureRoot::new("missing-controls");
        fs::create_dir_all(
            fixture
                .model_pack_root()
                .join(MUSIC_MODEL_PACK_ID)
                .join("1.0.0"),
        )
        .expect("bare ModelPack directory");
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), BTreeMap::new());

        let overview = inspector.overview().expect("overview");
        let music = overview
            .pack(ModelRuntimeCapability::Music)
            .expect("music pack state");

        assert_eq!(music.status, ModelPackRuntimeStatus::Invalid);
        assert_eq!(
            inspector.resolve_music().expect_err("invalid pack").code,
            ModelRuntimeErrorCode::ModelPackInvalid
        );
    }

    #[test]
    fn version_entry_budget_accepts_n_and_rejects_n_plus_one() {
        let fixture = FixtureRoot::new("version-budget");
        let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
        let mut limits = ModelPackLimits::default();
        limits.max_versions = 1;
        let inspector =
            ModelRuntimeInspector::new(fixture.portable_paths(), catalog).with_limits(limits);

        assert_eq!(
            inspector
                .overview()
                .expect("N entries must be readable")
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Installed
        );

        fs::create_dir_all(
            fixture
                .model_pack_root()
                .join(MUSIC_MODEL_PACK_ID)
                .join("2.0.0"),
        )
        .expect("N+1 version directory");

        assert_eq!(
            inspector
                .overview()
                .expect("over-budget pack projects as a state")
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Invalid
        );
        assert_eq!(
            inspector
                .resolve_music()
                .expect_err("over-budget pack")
                .code,
            ModelRuntimeErrorCode::ModelPackInvalid
        );
    }

    #[test]
    fn version_entry_budget_counts_non_directory_entries() {
        let fixture = FixtureRoot::new("version-budget-ordinary-file");
        let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
        let mut limits = ModelPackLimits::default();
        limits.max_versions = 1;
        fs::write(
            fixture
                .model_pack_root()
                .join(MUSIC_MODEL_PACK_ID)
                .join("not-a-version-directory.txt"),
            b"ordinary entry still consumes the version budget",
        )
        .expect("ordinary identity-directory entry");
        let inspector =
            ModelRuntimeInspector::new(fixture.portable_paths(), catalog).with_limits(limits);

        assert_eq!(
            inspector
                .overview()
                .expect("over-budget state")
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Invalid
        );
    }

    #[test]
    fn shared_inventory_root_access_failure_remains_a_top_level_io_error() {
        let fixture = FixtureRoot::new("inventory-root-io");
        let paths = fixture.portable_paths();
        fs::remove_dir_all(fixture.model_pack_root()).expect("remove owned inventory root");
        let inspector = ModelRuntimeInspector::new(paths, BTreeMap::new());

        assert_eq!(
            inspector
                .overview()
                .expect_err("missing shared inventory root")
                .code,
            ModelRuntimeErrorCode::ModelPackIoError
        );
    }

    #[test]
    fn unreadable_pack_projection_keeps_the_other_capability_available() {
        let fixture = FixtureRoot::new("isolated-io-projection");
        let catalog =
            fixture.write_pack(SOUND_EFFECTS_MODEL_PACK_ID, "1.0.0", "stable-audio-3", None);
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);
        let overview = inspector.overview_from_assessments(
            PackAssessment::Unreadable("a fixture pack file cannot be read".to_owned()),
            inspector.assess(SOUND_EFFECTS_PACK),
        );

        assert!(!overview.music_ready);
        assert!(overview.sound_effects_ready);
        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Invalid
        );
        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::SoundEffects)
                .expect("sound-effect state")
                .status,
            ModelPackRuntimeStatus::Installed
        );
        assert_eq!(
            inspector
                .error_for(
                    MUSIC_PACK,
                    PackAssessment::Unreadable("a fixture pack file cannot be read".to_owned()),
                )
                .code,
            ModelRuntimeErrorCode::ModelPackIoError
        );
    }

    #[test]
    fn valid_music_fixture_only_unlocks_music() {
        let fixture = FixtureRoot::new("music-only");
        let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.2.0", "acestep-1.5", None);
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        let overview = inspector.overview().expect("overview");
        assert!(overview.music_ready);
        assert!(!overview.sound_effects_ready);
        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Installed
        );
        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::SoundEffects)
                .expect("sound-effect state")
                .status,
            ModelPackRuntimeStatus::Missing
        );
        let resolution = inspector.resolve_music().expect("music resolution");
        assert_eq!(
            resolution.source,
            ModelRuntimeResolutionSource::ExternalModelPack
        );
        assert!(resolution.source_root.is_some());
    }

    #[test]
    fn valid_sound_effect_fixture_only_unlocks_sound_effects() {
        let fixture = FixtureRoot::new("sfx-only");
        let catalog =
            fixture.write_pack(SOUND_EFFECTS_MODEL_PACK_ID, "1.0.0", "stable-audio-3", None);
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        let overview = inspector.overview().expect("overview");
        assert!(!overview.music_ready);
        assert!(overview.sound_effects_ready);
        assert!(inspector.resolve_sound_effects().is_ok());
    }

    #[test]
    fn payload_hash_tampering_is_invalid() {
        let fixture = FixtureRoot::new("tamper");
        let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
        fs::write(
            fixture
                .model_pack_root()
                .join(MUSIC_MODEL_PACK_ID)
                .join("1.0.0/models/weights.bin"),
            b"tampered",
        )
        .expect("tamper fixture payload");
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        assert_eq!(
            inspector
                .overview()
                .expect("overview")
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Invalid
        );
    }

    #[test]
    fn unpacked_directory_scan_enforces_directory_entry_and_depth_budgets() {
        for budget in ["directories", "entries", "depth"] {
            let fixture = FixtureRoot::new(budget);
            let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
            let mut limits = ModelPackLimits::default();
            match budget {
                "directories" => limits.max_directories = 0,
                "entries" => limits.max_entries = 1,
                "depth" => limits.max_depth = 1,
                _ => unreachable!("test budget is fixed"),
            }
            let inspector =
                ModelRuntimeInspector::new(fixture.portable_paths(), catalog).with_limits(limits);

            assert_eq!(
                inspector
                    .overview()
                    .expect("overview")
                    .pack(ModelRuntimeCapability::Music)
                    .expect("music state")
                    .status,
                ModelPackRuntimeStatus::Invalid,
                "{budget} budget must reject the unpacked ModelPack"
            );
            assert_eq!(
                inspector
                    .resolve_music()
                    .expect_err("over-budget ModelPack")
                    .code,
                ModelRuntimeErrorCode::ModelPackInvalid
            );
        }
    }

    #[test]
    fn unpacked_directory_scan_fails_closed_for_undeclared_empty_directories() {
        let fixture = FixtureRoot::new("undeclared-empty-directory");
        let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
        fs::create_dir_all(
            fixture
                .model_pack_root()
                .join(MUSIC_MODEL_PACK_ID)
                .join("1.0.0")
                .join("empty")
                .join("nested"),
        )
        .expect("undeclared empty directory");
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        assert_eq!(
            inspector
                .resolve_music()
                .expect_err("undeclared directory")
                .code,
            ModelRuntimeErrorCode::ModelPackInvalid
        );
    }

    #[test]
    fn engine_or_protocol_or_runtime_version_mismatch_is_incompatible() {
        for mismatch in ["engine", "protocol", "runtime-version", "app-version"] {
            let fixture = FixtureRoot::new(mismatch);
            let mut binding = standard_binding(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", true);
            match mismatch {
                "engine" => binding["engine"] = json!("stable-audio-3"),
                "protocol" => binding["worker_protocol_version"] = json!(2),
                "runtime-version" => binding["runtime_version"] = json!("other-runtime"),
                "app-version" => {
                    binding["application_version"]["minimum_inclusive"] = json!("2.0.0");
                    binding["application_version"]["maximum_exclusive"] = json!("3.0.0");
                }
                _ => unreachable!("test case is fixed"),
            }
            let catalog =
                fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", Some(binding));
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

            assert_eq!(
                inspector
                    .resolve_music()
                    .expect_err("incompatible binding")
                    .code,
                ModelRuntimeErrorCode::ModelPackIncompatible
            );
        }
    }

    #[test]
    fn invalid_runtime_version_format_is_rejected_before_manifest_compatibility() {
        for (name, runtime_version) in [
            ("runtime-version-empty", String::new()),
            ("runtime-version-too-long", "x".repeat(129)),
            ("runtime-version-control", "fixture\nversion".to_owned()),
        ] {
            let fixture = FixtureRoot::new(name);
            let mut binding = standard_binding(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", true);
            binding["runtime_version"] = json!(runtime_version);
            let catalog =
                fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", Some(binding));
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

            assert_eq!(
                inspector
                    .resolve_music()
                    .expect_err("invalid runtime-version format")
                    .code,
                ModelRuntimeErrorCode::ModelPackInvalid
            );
        }
    }

    #[test]
    fn semantic_version_parser_matches_the_runtime_binding_schema_boundaries() {
        let nineteen_digits = "9999999999999999999";
        let twenty_digits = "11111111111111111111";
        for (value, accepted) in [
            ("1.0.0".to_owned(), true),
            (format!("{nineteen_digits}.0.0"), true),
            (format!("{twenty_digits}.0.0"), false),
            ("+1.0.0".to_owned(), false),
            ("1..0".to_owned(), false),
            ("١.0.0".to_owned(), false),
            ("1.0.0.0".to_owned(), false),
        ] {
            assert_eq!(
                parse_semantic_version(&value).is_some(),
                accepted,
                "semantic version case {value:?}"
            );
        }
    }

    #[test]
    fn runtime_binding_numeric_constants_follow_json_numeric_value_semantics() {
        for literal in ["1", "1.0", "1e0"] {
            let fixture = FixtureRoot::new(&format!("numeric-constant-{literal}"));
            fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
            let catalog = fixture.replace_runtime_binding_with_raw_json(
                MUSIC_MODEL_PACK_ID,
                "1.0.0",
                &raw_binding_document(literal, literal, Some("\"source\"")),
            );
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

            assert!(
                inspector.resolve_music().is_ok(),
                "JSON numeric literal {literal:?} must be accepted as const 1"
            );
        }
    }

    #[test]
    fn runtime_binding_rejects_bad_numeric_constants_and_source_root_null() {
        for (name, schema_version, worker_protocol_version, source_root, expected_code) in [
            (
                "schema-version-two",
                "2",
                "1",
                Some("\"source\""),
                ModelRuntimeErrorCode::ModelPackInvalid,
            ),
            (
                "worker-protocol-two",
                "1",
                "2",
                Some("\"source\""),
                ModelRuntimeErrorCode::ModelPackIncompatible,
            ),
            (
                "schema-version-string",
                "\"1\"",
                "1",
                Some("\"source\""),
                ModelRuntimeErrorCode::ModelPackInvalid,
            ),
            (
                "worker-protocol-boolean",
                "1",
                "true",
                Some("\"source\""),
                ModelRuntimeErrorCode::ModelPackInvalid,
            ),
            (
                "schema-version-null",
                "null",
                "1",
                Some("\"source\""),
                ModelRuntimeErrorCode::ModelPackInvalid,
            ),
            (
                "source-root-null",
                "1",
                "1",
                Some("null"),
                ModelRuntimeErrorCode::ModelPackInvalid,
            ),
        ] {
            let fixture = FixtureRoot::new(name);
            fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
            let catalog = fixture.replace_runtime_binding_with_raw_json(
                MUSIC_MODEL_PACK_ID,
                "1.0.0",
                &raw_binding_document(schema_version, worker_protocol_version, source_root),
            );
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

            assert_eq!(
                inspector.resolve_music().expect_err(name).code,
                expected_code,
                "binding case {name}"
            );
        }
    }

    #[test]
    fn source_root_omission_is_engine_specific() {
        let music_fixture = FixtureRoot::new("music-source-root-omitted");
        let mut music_binding = standard_binding(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", true);
        music_binding
            .as_object_mut()
            .expect("binding object")
            .remove("source_root");
        let music_catalog = music_fixture.write_pack(
            MUSIC_MODEL_PACK_ID,
            "1.0.0",
            "acestep-1.5",
            Some(music_binding),
        );
        let music_inspector =
            ModelRuntimeInspector::new(music_fixture.portable_paths(), music_catalog);
        assert_eq!(
            music_inspector
                .resolve_music()
                .expect_err("music source_root is required")
                .code,
            ModelRuntimeErrorCode::ModelPackInvalid
        );

        let sound_fixture = FixtureRoot::new("sound-source-root-omitted");
        let sound_catalog =
            sound_fixture.write_pack(SOUND_EFFECTS_MODEL_PACK_ID, "1.0.0", "stable-audio-3", None);
        let sound_inspector =
            ModelRuntimeInspector::new(sound_fixture.portable_paths(), sound_catalog);
        assert!(
            sound_inspector.resolve_sound_effects().is_ok(),
            "SFX bindings may omit source_root"
        );

        let sound_null_fixture = FixtureRoot::new("sound-source-root-null");
        let mut sound_null_binding = standard_binding(
            SOUND_EFFECTS_MODEL_PACK_ID,
            "1.0.0",
            "stable-audio-3",
            false,
        );
        sound_null_binding["source_root"] = Value::Null;
        let sound_null_catalog = sound_null_fixture.write_pack(
            SOUND_EFFECTS_MODEL_PACK_ID,
            "1.0.0",
            "stable-audio-3",
            Some(sound_null_binding),
        );
        let sound_null_inspector =
            ModelRuntimeInspector::new(sound_null_fixture.portable_paths(), sound_null_catalog);
        assert_eq!(
            sound_null_inspector
                .resolve_sound_effects()
                .expect_err("explicit SFX source_root null is invalid")
                .code,
            ModelRuntimeErrorCode::ModelPackInvalid
        );
    }

    #[test]
    fn sound_effect_slot_accepts_a_verified_moss_v2_python_312_pack() {
        let fixture = FixtureRoot::new("moss-v2-engine");
        let catalog = fixture.write_pack(
            SOUND_EFFECTS_MODEL_PACK_ID,
            "2.0.0",
            "moss-soundeffect-v2",
            None,
        );
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        let resolution = inspector
            .resolve_sound_effects()
            .expect("verified MOSS v2 pack");
        assert_eq!(resolution.engine, "moss-soundeffect-v2");
        assert_eq!(resolution.pack_id, SOUND_EFFECTS_MODEL_PACK_ID);
        assert_eq!(resolution.version, "2.0.0");
        assert!(resolution.source_root.is_none());
    }

    #[test]
    fn stable_audio_runtime_requires_and_projects_an_exact_model_variant() {
        let medium_fixture = FixtureRoot::new("stable-audio-medium-variant");
        let mut medium_binding = standard_binding(
            SOUND_EFFECTS_MODEL_PACK_ID,
            "3.0.0",
            "stable-audio-3",
            false,
        );
        medium_binding["model_variant"] = json!("medium");
        let medium_catalog = medium_fixture.write_pack(
            SOUND_EFFECTS_MODEL_PACK_ID,
            "3.0.0",
            "stable-audio-3",
            Some(medium_binding),
        );
        let medium = ModelRuntimeInspector::new(medium_fixture.portable_paths(), medium_catalog)
            .resolve_sound_effects()
            .expect("verified Medium runtime binding");
        assert_eq!(medium.engine, "stable-audio-3");
        assert_eq!(medium.model_variant.as_deref(), Some("medium"));

        for (name, engine, mutation) in [
            ("missing", "stable-audio-3", None),
            ("wrong-case", "stable-audio-3", Some("Medium")),
            ("unknown", "stable-audio-3", Some("large")),
            ("moss-leak", "moss-soundeffect-v2", Some("medium")),
        ] {
            let fixture = FixtureRoot::new(name);
            let mut binding = standard_binding(SOUND_EFFECTS_MODEL_PACK_ID, "1.0.0", engine, false);
            match mutation {
                Some(value) => binding["model_variant"] = json!(value),
                None => {
                    binding
                        .as_object_mut()
                        .expect("binding object")
                        .remove("model_variant");
                }
            }
            let catalog =
                fixture.write_pack(SOUND_EFFECTS_MODEL_PACK_ID, "1.0.0", engine, Some(binding));
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);
            assert_eq!(
                inspector
                    .resolve_sound_effects()
                    .expect_err("invalid model variant binding")
                    .code,
                ModelRuntimeErrorCode::ModelPackInvalid,
                "variant case {name}"
            );
        }
    }

    #[test]
    fn absolute_traversal_and_undeclared_binding_paths_are_rejected() {
        for (name, path) in [
            ("absolute", "C:/outside/python.exe"),
            ("traversal", "../python.exe"),
            ("undeclared", "runtime/missing.exe"),
        ] {
            let fixture = FixtureRoot::new(name);
            let mut binding = standard_binding(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", true);
            binding["python_executable"] = json!(path);
            let catalog =
                fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", Some(binding));
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

            assert_eq!(
                inspector
                    .resolve_music()
                    .expect_err("invalid binding path")
                    .code,
                ModelRuntimeErrorCode::ModelPackInvalid
            );
        }
    }

    #[test]
    fn binding_path_parser_matches_the_schema_forbidden_component_rules() {
        for path in [
            "",
            "folder/",
            "folder//file",
            "folder./file",
            "folder /file",
            "con/file",
            "Lpt9/payload",
            "AUX.txt/payload",
            "folder\\file",
            "folder/\nfile",
        ] {
            assert!(
                validate_binding_relative_path(path).is_err(),
                "{path:?} must be rejected"
            );
        }
        assert!(validate_binding_relative_path("runtime/python.exe").is_ok());
    }

    #[test]
    fn music_source_root_requires_a_declared_runtime_payload() {
        let fixture = FixtureRoot::new("source-root-role");
        let mut binding = standard_binding(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", true);
        binding["source_root"] = json!("licenses");
        let catalog =
            fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", Some(binding));
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        assert_eq!(
            inspector
                .resolve_music()
                .expect_err("source root without a runtime payload")
                .code,
            ModelRuntimeErrorCode::ModelPackInvalid
        );
    }

    #[test]
    fn strict_binding_parser_rejects_unknown_and_identity_mismatch_fields() {
        for mismatch in ["unknown", "pack-id", "pack-version", "unsafe-pack-version"] {
            let fixture = FixtureRoot::new(mismatch);
            let mut binding = standard_binding(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", true);
            match mismatch {
                "unknown" => binding["unexpected_field"] = json!(true),
                "pack-id" => binding["pack_id"] = json!("other-pack"),
                "pack-version" => binding["pack_version"] = json!("9.9.9"),
                "unsafe-pack-version" => binding["pack_version"] = json!("con"),
                _ => unreachable!("test case is fixed"),
            }
            let catalog =
                fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", Some(binding));
            let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

            assert_eq!(
                inspector.resolve_music().expect_err("invalid binding").code,
                ModelRuntimeErrorCode::ModelPackInvalid
            );
        }
    }

    #[test]
    fn portable_mode_never_reads_a_neighboring_source_offline_cache() {
        let fixture = FixtureRoot::new("portable-no-legacy");
        write_source_development_legacy_music(&fixture.source_root);
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), BTreeMap::new());

        let overview = inspector.overview().expect("portable overview");

        assert_eq!(
            overview
                .pack(ModelRuntimeCapability::Music)
                .expect("music state")
                .status,
            ModelPackRuntimeStatus::Missing
        );
    }

    #[test]
    fn source_development_legacy_resolution_is_explicitly_mode_bound() {
        let fixture = FixtureRoot::new("legacy");
        write_source_development_legacy_music(&fixture.source_root);
        let paths =
            RuntimePaths::resolve_with_explicit_inputs(&fixture.source_root, None, None, None)
                .expect("source-development paths");
        let inspector = ModelRuntimeInspector::new(paths, BTreeMap::new());

        let resolution = inspector.resolve_music().expect("legacy music resolution");

        assert_eq!(resolution.mode, ModelRuntimeMode::SourceDevelopment);
        assert_eq!(
            resolution.source,
            ModelRuntimeResolutionSource::SourceDevelopmentLegacy
        );
    }

    #[test]
    fn highest_compatible_semantic_version_is_selected_deterministically() {
        let fixture = FixtureRoot::new("highest-version");
        let mut catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "2.0.0", "acestep-1.5", None);
        catalog.extend(fixture.write_pack(MUSIC_MODEL_PACK_ID, "10.0.0", "acestep-1.5", None));
        let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);

        assert_eq!(
            inspector.resolve_music().expect("highest pack").version,
            "10.0.0"
        );
        assert_eq!(
            compare_pack_versions("10.0.0", "2.0.0"),
            std::cmp::Ordering::Greater
        );
        assert!(select_highest_compatible_resolution(Vec::new()).is_none());
    }

    #[test]
    fn version_components_reject_windows_normalization_hazards() {
        for version in ["CON", "con.txt", "Lpt9", "COM1.model", "1.0.", "1.0 "] {
            assert!(
                !is_safe_pack_component(version),
                "{version:?} must not be a valid ModelPack version directory"
            );
        }
        assert!(is_safe_pack_component("1.0.0"));
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn symlink_escape_is_rejected_or_explicitly_skipped_when_unavailable() {
        let fixture = FixtureRoot::new("symlink");
        let catalog = fixture.write_pack(MUSIC_MODEL_PACK_ID, "1.0.0", "acestep-1.5", None);
        let payload = fixture
            .model_pack_root()
            .join(MUSIC_MODEL_PACK_ID)
            .join("1.0.0/models/weights.bin");
        let outside = fixture.root.join("outside-weights.bin");
        fs::write(&outside, b"outside").expect("outside payload");
        fs::remove_file(&payload).expect("remove fixture payload before symlink");

        match create_file_symlink(&outside, &payload) {
            Ok(()) => {
                let inspector = ModelRuntimeInspector::new(fixture.portable_paths(), catalog);
                assert_eq!(
                    inspector.resolve_music().expect_err("symlink escape").code,
                    ModelRuntimeErrorCode::ModelPackInvalid
                );
            }
            Err(error) => {
                eprintln!(
                    "symlink escape test skipped because the environment denied symlink creation: {error}"
                );
            }
        }
    }

    struct FixtureRoot {
        root: PathBuf,
        source_root: PathBuf,
        portable_root: PathBuf,
    }

    impl FixtureRoot {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "timbre-model-runtime-{name}-{}-{}",
                std::process::id(),
                TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&root);
            let source_root = root.join("source");
            let portable_root = root.join("portable");
            fs::create_dir_all(&source_root).expect("source fixture root");
            fs::create_dir_all(portable_root.join("runtime")).expect("portable runtime directory");
            fs::create_dir_all(portable_root.join("workers")).expect("portable workers directory");
            fs::create_dir_all(portable_root.join("modelpacks")).expect("portable ModelPack root");
            fs::write(portable_root.join("Timbre.exe"), b"fixture executable")
                .expect("portable executable");
            Self {
                root,
                source_root,
                portable_root,
            }
        }

        fn model_pack_root(&self) -> PathBuf {
            self.portable_root.join("modelpacks")
        }

        fn portable_paths(&self) -> RuntimePaths {
            RuntimePaths::resolve_with_explicit_inputs(
                &self.source_root,
                Some(&self.portable_root.join("Timbre.exe")),
                None,
                None,
            )
            .expect("portable fixture paths")
        }

        fn write_pack(
            &self,
            pack_id: &str,
            version: &str,
            engine: &str,
            binding_override: Option<Value>,
        ) -> ModelPackTrustCatalog {
            let pack_root = self.model_pack_root().join(pack_id).join(version);
            let requires_source = engine == "acestep-1.5";
            let binding = binding_override
                .unwrap_or_else(|| standard_binding(pack_id, version, engine, requires_source));
            let binding_bytes = serde_json::to_vec(&binding).expect("runtime binding JSON");
            let mut payloads = vec![
                ("runtime/python.exe", b"python fixture".to_vec(), "runtime"),
                (
                    if requires_source {
                        "workers/music_worker.py"
                    } else {
                        "workers/sfx_worker.py"
                    },
                    b"worker fixture".to_vec(),
                    "worker-entrypoint",
                ),
                ("models/weights.bin", b"model fixture".to_vec(), "model"),
                (
                    "licenses/code.txt",
                    b"approved license evidence".to_vec(),
                    "license",
                ),
                ("timbre-runtime.v1.json", binding_bytes, "runtime"),
            ];
            if requires_source {
                payloads.push(("source/package.txt", b"source fixture".to_vec(), "runtime"));
            }
            for (path, bytes, _) in &payloads {
                let output = pack_root.join(path);
                fs::create_dir_all(output.parent().expect("payload parent"))
                    .expect("payload parent directory");
                fs::write(output, bytes).expect("payload file");
            }
            let worker_entrypoint = if requires_source {
                "workers/music_worker.py"
            } else {
                "workers/sfx_worker.py"
            };
            let manifest = json!({
                "schema_version": 1,
                "pack_id": pack_id,
                "version": version,
                "tasks": [if requires_source { "music" } else { "sfx" }],
                "languages": ["en"],
                "source": "fixture",
                "runtime": {
                    "kind": if engine == "moss-soundeffect-v2" {
                        "python-3.12-worker"
                    } else {
                        "python-3.11-worker"
                    },
                    "version": "fixture-runtime-1",
                    "entrypoint": worker_entrypoint,
                    "protocol_version": 1
                },
                "licenses": {
                    "code": license_record(),
                    "weights": license_record(),
                    "voices": license_record(),
                    "dependencies": license_record(),
                    "outputs": license_record()
                },
                "minimum_hardware": { "ram_mib": 1, "vram_mib": 0 },
                "files": payloads.iter().map(|(path, bytes, role)| json!({
                    "path": path,
                    "sha256": sha256(bytes),
                    "size_bytes": bytes.len(),
                    "role": role
                })).collect::<Vec<_>>(),
                "known_limitations": [],
                "security": {
                    "network": "none",
                    "install_scripts": "forbidden",
                    "write_scope": "job-staging-only"
                }
            });
            let manifest_bytes = serde_json::to_vec(&manifest).expect("manifest JSON");
            fs::write(pack_root.join("modelpack.json"), &manifest_bytes).expect("manifest file");
            let manifest_hash = sha256(&manifest_bytes);
            let signature = json!({
                "schema_version": 1,
                "algorithm": "catalog-pinned-sha256-v1",
                "key_id": format!("fixture-{}-{}", pack_id, version),
                "signed_manifest_sha256": manifest_hash
            });
            fs::write(
                pack_root.join("modelpack.sig.json"),
                serde_json::to_vec(&signature).expect("signature JSON"),
            )
            .expect("signature file");

            BTreeMap::from([(format!("fixture-{}-{}", pack_id, version), manifest_hash)])
        }

        fn replace_runtime_binding_with_raw_json(
            &self,
            pack_id: &str,
            version: &str,
            raw_binding: &str,
        ) -> ModelPackTrustCatalog {
            let pack_root = self.model_pack_root().join(pack_id).join(version);
            let binding_bytes = raw_binding.as_bytes();
            fs::write(pack_root.join("timbre-runtime.v1.json"), binding_bytes)
                .expect("replace runtime binding fixture");

            let manifest_path = pack_root.join("modelpack.json");
            let mut manifest: Value =
                serde_json::from_slice(&fs::read(&manifest_path).expect("read fixture manifest"))
                    .expect("parse fixture manifest");
            let binding_file = manifest["files"]
                .as_array_mut()
                .expect("fixture manifest files")
                .iter_mut()
                .find(|file| file["path"] == "timbre-runtime.v1.json")
                .expect("runtime binding manifest file");
            binding_file["sha256"] = json!(sha256(binding_bytes));
            binding_file["size_bytes"] = json!(binding_bytes.len());
            let manifest_bytes = serde_json::to_vec(&manifest).expect("serialize fixture manifest");
            fs::write(&manifest_path, &manifest_bytes).expect("update fixture manifest");

            let manifest_hash = sha256(&manifest_bytes);
            fs::write(
                pack_root.join("modelpack.sig.json"),
                serde_json::to_vec(&json!({
                    "schema_version": 1,
                    "algorithm": "catalog-pinned-sha256-v1",
                    "key_id": format!("fixture-{}-{}", pack_id, version),
                    "signed_manifest_sha256": manifest_hash
                }))
                .expect("serialize fixture catalog pin"),
            )
            .expect("update fixture catalog pin");

            BTreeMap::from([(format!("fixture-{}-{}", pack_id, version), manifest_hash)])
        }
    }

    impl Drop for FixtureRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn standard_binding(pack_id: &str, version: &str, engine: &str, source: bool) -> Value {
        let worker_entrypoint = if source {
            "workers/music_worker.py"
        } else {
            "workers/sfx_worker.py"
        };
        let mut binding = json!({
            "schema_version": 1,
            "pack_id": pack_id,
            "pack_version": version,
            "engine": engine,
            "worker_protocol_version": 1,
            "runtime_version": "fixture-runtime-1",
            "application_version": {
                "minimum_inclusive": "1.0.0",
                "maximum_exclusive": "2.0.0"
            },
            "python_executable": "runtime/python.exe",
            "worker_entrypoint": worker_entrypoint,
            "model_root": "models"
        });
        if source {
            binding["source_root"] = json!("source");
        }
        if engine == "stable-audio-3" {
            binding["model_variant"] = json!("small-sfx");
        }
        binding
    }

    fn raw_binding_document(
        schema_version: &str,
        worker_protocol_version: &str,
        source_root: Option<&str>,
    ) -> String {
        let source_root = source_root.map_or_else(String::new, |value| {
            format!(",\n  \"source_root\": {value}")
        });
        format!(
            r#"{{
  "schema_version": {schema_version},
  "pack_id": "acestep-1.5-music",
  "pack_version": "1.0.0",
  "engine": "acestep-1.5",
  "worker_protocol_version": {worker_protocol_version},
  "runtime_version": "fixture-runtime-1",
  "application_version": {{
    "minimum_inclusive": "1.0.0",
    "maximum_exclusive": "2.0.0"
  }},
  "python_executable": "runtime/python.exe",
  "worker_entrypoint": "workers/music_worker.py",
  "model_root": "models"{source_root}
}}"#
        )
    }

    fn license_record() -> Value {
        json!({
            "identifier": "LicenseRef-Fixture",
            "status": "approved",
            "evidence_path": "licenses/code.txt"
        })
    }

    fn sha256(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn write_source_development_legacy_music(source_root: &Path) {
        let files = [
            "offline-cache/ACE-Step-1.5-v0.1.8/.venv/Scripts/python.exe",
            "workers/music/worker.py",
        ];
        for relative in files {
            let path = source_root.join(relative);
            fs::create_dir_all(path.parent().expect("legacy parent")).expect("legacy parent");
            fs::write(path, b"legacy fixture").expect("legacy file");
        }
        fs::create_dir_all(
            source_root
                .join("offline-cache/models/ACE-Step1.5/19671f406d603126926c1b7e2adc169acbcade22"),
        )
        .expect("legacy model root");
    }

    #[cfg(unix)]
    fn create_file_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    #[cfg(windows)]
    fn create_file_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(target, link)
    }
}
