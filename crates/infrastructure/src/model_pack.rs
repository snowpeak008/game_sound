//! Bounded, script-free installation of offline `ModelPack` archives.

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

pub(crate) const MANIFEST_NAME: &str = "modelpack.json";
pub(crate) const SIGNATURE_NAME: &str = "modelpack.sig.json";
pub(crate) const TIMBRE_RUNTIME_BINDING_NAME: &str = "timbre-runtime.v1.json";
const REGISTRY_NAME: &str = "registry.v1.json";
pub const MUSIC_MODEL_PACK_ID: &str = timbre_application::MUSIC_MODEL_PACK_ID;
pub const SFX_MODEL_PACK_ID: &str = timbre_application::SOUND_EFFECTS_MODEL_PACK_ID;

/// Hard bounds applied to ModelPack archive inspection and unpacked-directory scans.
#[derive(Clone, Copy, Debug)]
pub struct ModelPackLimits {
    /// Maximum filesystem entries allowed directly below one product ModelPack
    /// identity directory (`<modelpacks>/<pack-id>/`). Every entry counts,
    /// including malformed names, files, links, and other unsupported types.
    /// This keeps version discovery bounded before candidates are sorted.
    pub max_versions: usize,
    pub max_files: usize,
    /// Maximum number of non-root directories in a manually unpacked ModelPack.
    pub max_directories: usize,
    /// Maximum total non-root filesystem entries in a manually unpacked ModelPack.
    pub max_entries: usize,
    /// Maximum component depth of a manually unpacked ModelPack entry.
    pub max_depth: usize,
    pub max_single_file_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for ModelPackLimits {
    fn default() -> Self {
        Self {
            max_versions: 64,
            max_files: 4096,
            max_directories: 4096,
            max_entries: 8192,
            max_depth: 64,
            max_single_file_bytes: 16 * 1024 * 1024 * 1024,
            max_total_bytes: 64 * 1024 * 1024 * 1024,
        }
    }
}

/// Immutable offline trust catalog. The key identifies a catalog authority and
/// the value is the exact SHA-256 of the approved manifest bytes.
pub type ModelPackTrustCatalog = BTreeMap<String, String>;

/// A fully verified unpacked ModelPack directory. This is crate-private because
/// application code consumes only the filesystem-independent runtime overview.
#[derive(Debug, Clone)]
pub(crate) struct VerifiedModelPackDirectory {
    pub(crate) root: PathBuf,
    pub(crate) pack_id: String,
    pub(crate) version: String,
    /// SHA-256 of the catalog-pinned manifest whose declared payloads were all verified during
    /// this inspection. This path-free identity lets route admission bind a live ModelPack
    /// closure without guessing semantic model variants from a directory name.
    pub(crate) manifest_sha256: String,
    pub(crate) tasks: BTreeSet<String>,
    pub(crate) runtime_kind: String,
    pub(crate) runtime_version: String,
    pub(crate) runtime_entrypoint: String,
    pub(crate) worker_protocol_version: u32,
    pub(crate) declared_files: BTreeMap<String, VerifiedModelPackFile>,
    pub(crate) runtime_binding_bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct VerifiedModelPackFile {
    pub(crate) role: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelPackDirectoryInspectionErrorKind {
    Invalid,
    Io,
}

#[derive(Debug, Clone)]
pub(crate) struct ModelPackDirectoryInspectionError {
    kind: ModelPackDirectoryInspectionErrorKind,
    detail: String,
}

impl ModelPackDirectoryInspectionError {
    fn invalid(detail: impl Into<String>) -> Self {
        Self {
            kind: ModelPackDirectoryInspectionErrorKind::Invalid,
            detail: detail.into(),
        }
    }

    fn io(detail: impl Into<String>) -> Self {
        Self {
            kind: ModelPackDirectoryInspectionErrorKind::Io,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub(crate) const fn kind(&self) -> ModelPackDirectoryInspectionErrorKind {
        self.kind
    }

    #[must_use]
    pub(crate) fn detail(&self) -> &str {
        &self.detail
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelPackErrorCode {
    ArchiveInvalid,
    ArchiveLimitExceeded,
    PathTraversalBlocked,
    LinkBlocked,
    ManifestInvalid,
    SignatureUntrusted,
    HashMismatch,
    LicenseBlocked,
    RuntimeBlocked,
    AlreadyInstalled,
    Io,
}

impl ModelPackErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ArchiveInvalid => "MODELPACK_ARCHIVE_INVALID",
            Self::ArchiveLimitExceeded => "MODELPACK_ARCHIVE_LIMIT_EXCEEDED",
            Self::PathTraversalBlocked => "MODELPACK_PATH_TRAVERSAL_BLOCKED",
            Self::LinkBlocked => "MODELPACK_LINK_BLOCKED",
            Self::ManifestInvalid => "MODELPACK_MANIFEST_INVALID",
            Self::SignatureUntrusted => "MODELPACK_SIGNATURE_UNTRUSTED",
            Self::HashMismatch => "MODELPACK_HASH_MISMATCH",
            Self::LicenseBlocked => "MODELPACK_LICENSE_BLOCKED",
            Self::RuntimeBlocked => "MODELPACK_RUNTIME_BLOCKED",
            Self::AlreadyInstalled => "MODELPACK_ALREADY_INSTALLED",
            Self::Io => "MODELPACK_IO_ERROR",
        }
    }
}

#[derive(Debug)]
pub struct ModelPackInstallError {
    code: ModelPackErrorCode,
    detail: String,
}

impl ModelPackInstallError {
    fn new(code: ModelPackErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub const fn code(&self) -> ModelPackErrorCode {
        self.code
    }
}

impl fmt::Display for ModelPackInstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code.as_str(), self.detail)
    }
}

impl Error for ModelPackInstallError {}

impl From<io::Error> for ModelPackInstallError {
    fn from(error: io::Error) -> Self {
        Self::new(ModelPackErrorCode::Io, error.to_string())
    }
}

impl From<zip::result::ZipError> for ModelPackInstallError {
    fn from(error: zip::result::ZipError) -> Self {
        Self::new(ModelPackErrorCode::ArchiveInvalid, error.to_string())
    }
}

#[derive(Debug)]
pub struct InstalledModelPack {
    pub pack_id: String,
    pub version: String,
    pub path: PathBuf,
    pub manifest_sha256: String,
    pub file_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelPackSource {
    InstalledRegistry,
    InstalledDirectory,
    LocalStaging,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedModelPack {
    pack_id: String,
    version: String,
    root: PathBuf,
    source: ModelPackSource,
    source_label: String,
}

impl ResolvedModelPack {
    #[must_use]
    pub fn pack_id(&self) -> &str {
        &self.pack_id
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub const fn source(&self) -> ModelPackSource {
        self.source
    }

    #[must_use]
    pub fn source_label(&self) -> &str {
        &self.source_label
    }
}

/// Read-only runtime registry that prefers promoted packs and supports explicit
/// local registrations while an offline pack awaits signed promotion.
#[derive(Debug, Clone)]
pub struct ModelPackRegistry {
    installed_root: PathBuf,
    local_packs: BTreeMap<String, ResolvedModelPack>,
}

impl ModelPackRegistry {
    #[must_use]
    pub fn new(installed_root: impl Into<PathBuf>) -> Self {
        Self {
            installed_root: installed_root.into(),
            local_packs: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn for_repository_root(repository_root: impl AsRef<Path>) -> Self {
        let repository_root = repository_root.as_ref();
        let mut registry = Self::new(repository_root.join("offline-cache/modelpacks"));
        registry.register_local_pack(
            SFX_MODEL_PACK_ID,
            "local-staging",
            repository_root
                .join("offline-cache/staging")
                .join(SFX_MODEL_PACK_ID),
            "offline-cache staging registration pending signed ModelPack promotion",
        );
        registry
    }

    /// Registers an explicit offline directory without installing or changing it.
    pub fn register_local_pack(
        &mut self,
        pack_id: impl Into<String>,
        version: impl Into<String>,
        root: impl Into<PathBuf>,
        source_label: impl Into<String>,
    ) {
        let pack_id = pack_id.into();
        self.local_packs.insert(
            pack_id.clone(),
            ResolvedModelPack {
                pack_id,
                version: version.into(),
                root: root.into(),
                source: ModelPackSource::LocalStaging,
                source_label: source_label.into(),
            },
        );
    }

    /// Resolves a promoted registry/install artifact before any local registration.
    #[must_use]
    pub fn resolve(&self, pack_id: &str) -> Option<ResolvedModelPack> {
        self.resolve_registry_entry(pack_id)
            .or_else(|| self.resolve_installed_directory(pack_id))
            .or_else(|| self.local_packs.get(pack_id).cloned())
    }

    fn resolve_registry_entry(&self, pack_id: &str) -> Option<ResolvedModelPack> {
        let bytes = fs::read(self.installed_root.join(REGISTRY_NAME)).ok()?;
        let registry: RuntimeRegistry = serde_json::from_slice(&bytes).ok()?;
        registry
            .packs
            .into_iter()
            .filter(|entry| entry.pack_id == pack_id && entry.state == "installed")
            .filter_map(|entry| {
                let root = safe_relative_join(&self.installed_root, &entry.install_dir)?;
                root.is_dir().then_some(ResolvedModelPack {
                    pack_id: entry.pack_id,
                    version: entry.version,
                    root,
                    source: ModelPackSource::InstalledRegistry,
                    source_label: REGISTRY_NAME.to_owned(),
                })
            })
            .max_by(|left, right| left.version.cmp(&right.version))
    }

    fn resolve_installed_directory(&self, pack_id: &str) -> Option<ResolvedModelPack> {
        if !safe_identifier(pack_id) {
            return None;
        }
        let pack_root = self.installed_root.join(pack_id);
        fs::read_dir(pack_root)
            .ok()?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let root = entry.path();
                if !root.is_dir() || !root.join(SIGNATURE_NAME).is_file() {
                    return None;
                }
                let manifest: ModelPackManifest =
                    serde_json::from_slice(&fs::read(root.join(MANIFEST_NAME)).ok()?).ok()?;
                (manifest.pack_id == pack_id
                    && manifest.version == entry.file_name().to_string_lossy())
                .then_some(ResolvedModelPack {
                    pack_id: manifest.pack_id,
                    version: manifest.version,
                    root,
                    source: ModelPackSource::InstalledDirectory,
                    source_label: "signed ModelPack install directory".to_owned(),
                })
            })
            .max_by(|left, right| left.version.cmp(&right.version))
    }
}

#[derive(Deserialize)]
struct RuntimeRegistry {
    packs: Vec<RuntimeRegistryEntry>,
}

#[derive(Deserialize)]
struct RuntimeRegistryEntry {
    pack_id: String,
    version: String,
    state: String,
    install_dir: String,
}

fn safe_relative_join(root: &Path, relative: &str) -> Option<PathBuf> {
    let relative = Path::new(relative);
    if relative.as_os_str().is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(root.join(relative))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelPackManifest {
    schema_version: u32,
    pack_id: String,
    version: String,
    tasks: Vec<String>,
    languages: Vec<String>,
    source: String,
    runtime: RuntimeDeclaration,
    licenses: LicenseMatrix,
    minimum_hardware: MinimumHardware,
    files: Vec<ModelPackFile>,
    known_limitations: Vec<String>,
    security: SecurityDeclaration,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuntimeDeclaration {
    kind: String,
    version: String,
    entrypoint: String,
    protocol_version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LicenseMatrix {
    code: LicenseRecord,
    weights: LicenseRecord,
    voices: LicenseRecord,
    dependencies: LicenseRecord,
    outputs: LicenseRecord,
}

impl LicenseMatrix {
    fn records(&self) -> [&LicenseRecord; 5] {
        [
            &self.code,
            &self.weights,
            &self.voices,
            &self.dependencies,
            &self.outputs,
        ]
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LicenseRecord {
    identifier: String,
    status: String,
    evidence_path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MinimumHardware {
    ram_mib: u64,
    vram_mib: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelPackFile {
    path: String,
    sha256: String,
    size_bytes: u64,
    role: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SecurityDeclaration {
    network: String,
    install_scripts: String,
    write_scope: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogPin {
    schema_version: u32,
    algorithm: String,
    key_id: String,
    signed_manifest_sha256: String,
}

const MAX_UNPACKED_CONTROL_FILE_BYTES: u64 = 1024 * 1024;

/// Inspects a manually unpacked ModelPack without writing, repairing, or
/// executing anything from that directory.
///
/// The caller supplies the expected identity from the `<pack-id>/<version>`
/// directory layout and a pinned offline catalog. Every payload is read
/// sequentially to verify its declared size and SHA-256 before a runtime
/// binding may be parsed.
pub(crate) fn inspect_unpacked_model_pack(
    pack_root: &Path,
    expected_pack_id: &str,
    expected_version: &str,
    trust_catalog: &ModelPackTrustCatalog,
    limits: ModelPackLimits,
) -> Result<VerifiedModelPackDirectory, ModelPackDirectoryInspectionError> {
    let pack_root = canonical_pack_directory(pack_root)?;
    let manifest_bytes = read_unpacked_control_file(&pack_root, MANIFEST_NAME)?;
    let signature_bytes = read_unpacked_control_file(&pack_root, SIGNATURE_NAME)?;
    let manifest: ModelPackManifest = serde_json::from_slice(&manifest_bytes).map_err(|error| {
        ModelPackDirectoryInspectionError::invalid(format!("invalid modelpack manifest: {error}"))
    })?;
    let signature: CatalogPin = serde_json::from_slice(&signature_bytes).map_err(|error| {
        ModelPackDirectoryInspectionError::invalid(format!(
            "invalid ModelPack catalog pin: {error}"
        ))
    })?;

    validate_manifest(&manifest).map_err(inspection_error_from_install_error)?;
    validate_unpacked_manifest_paths(&manifest)?;
    if manifest.pack_id != expected_pack_id || manifest.version != expected_version {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack manifest identity does not match its unpacked directory",
        ));
    }
    if !safe_pack_id(&signature.key_id) {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack catalog key identifier is invalid",
        ));
    }
    let manifest_hash = sha256_bytes(&manifest_bytes);
    validate_catalog_pin(&signature, &manifest_hash, trust_catalog)
        .map_err(inspection_error_from_install_error)?;

    let runtime_binding = manifest
        .files
        .iter()
        .find(|file| file.path == TIMBRE_RUNTIME_BINDING_NAME)
        .ok_or_else(|| {
            ModelPackDirectoryInspectionError::invalid(
                "timbre runtime binding is not declared by the ModelPack manifest",
            )
        })?;
    if runtime_binding.role != "runtime" {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "timbre runtime binding must be declared with the runtime role",
        ));
    }

    let mut expected_files: BTreeSet<String> = manifest
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    expected_files.insert(MANIFEST_NAME.to_owned());
    expected_files.insert(SIGNATURE_NAME.to_owned());
    if expected_files.len() > limits.max_files {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack manifest declares too many files",
        ));
    }
    let expected_directories = declared_unpacked_directories(&expected_files, limits)?;
    let actual_files = collect_unpacked_files(&pack_root, &expected_directories, limits)?;
    if actual_files != expected_files {
        if actual_files
            .iter()
            .any(|path| !expected_files.contains(path))
        {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack directory contains an undeclared payload",
            ));
        }
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack manifest references a missing payload",
        ));
    }

    for file in &manifest.files {
        verify_unpacked_declared_file(&pack_root, file, limits)?;
    }
    let runtime_binding_bytes = read_unpacked_declared_small_file(
        &pack_root,
        runtime_binding,
        MAX_UNPACKED_CONTROL_FILE_BYTES,
    )?;

    let declared_files = manifest
        .files
        .into_iter()
        .map(|file| (file.path, VerifiedModelPackFile { role: file.role }))
        .collect();
    Ok(VerifiedModelPackDirectory {
        root: pack_root,
        pack_id: manifest.pack_id,
        version: manifest.version,
        manifest_sha256: manifest_hash,
        tasks: manifest.tasks.into_iter().collect(),
        runtime_kind: manifest.runtime.kind,
        runtime_version: manifest.runtime.version,
        runtime_entrypoint: manifest.runtime.entrypoint,
        worker_protocol_version: manifest.runtime.protocol_version,
        declared_files,
        runtime_binding_bytes,
    })
}

fn inspection_error_from_install_error(
    error: ModelPackInstallError,
) -> ModelPackDirectoryInspectionError {
    if error.code == ModelPackErrorCode::Io {
        ModelPackDirectoryInspectionError::io(error.detail)
    } else {
        ModelPackDirectoryInspectionError::invalid(error.detail)
    }
}

fn validate_unpacked_manifest_paths(
    manifest: &ModelPackManifest,
) -> Result<(), ModelPackDirectoryInspectionError> {
    validate_unpacked_relative_path(&manifest.runtime.entrypoint)?;
    for license in manifest.licenses.records() {
        validate_unpacked_relative_path(&license.evidence_path)?;
    }

    let mut normalized_paths = BTreeSet::new();
    for file in &manifest.files {
        validate_unpacked_relative_path(&file.path)?;
        if !normalized_paths.insert(file.path.to_ascii_lowercase()) {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack manifest contains paths that collide after Windows normalization",
            ));
        }
    }
    Ok(())
}

fn validate_unpacked_relative_path(value: &str) -> Result<(), ModelPackDirectoryInspectionError> {
    if value.is_empty()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains('\\')
        || value.contains(':')
        || value.chars().any(char::is_control)
    {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack path is not a safe relative path",
        ));
    }
    for component in value.split('/') {
        if component.is_empty()
            || matches!(component, "." | "..")
            || component.ends_with(' ')
            || component.ends_with('.')
            || is_windows_device_name(component)
        {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack path contains an unsafe component",
            ));
        }
    }
    let path = Path::new(value);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack path is not a normal relative path",
        ));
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

fn canonical_pack_directory(path: &Path) -> Result<PathBuf, ModelPackDirectoryInspectionError> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("inspect ModelPack root: {error}"))
    })?;
    if metadata_is_link_or_reparse(&metadata) {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack root must not be a symbolic link or reparse point",
        ));
    }
    if !metadata.is_dir() {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack root is not a directory",
        ));
    }
    fs::canonicalize(path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("canonicalize ModelPack root: {error}"))
    })
}

fn read_unpacked_control_file(
    pack_root: &Path,
    name: &str,
) -> Result<Vec<u8>, ModelPackDirectoryInspectionError> {
    read_unpacked_file(pack_root, name, MAX_UNPACKED_CONTROL_FILE_BYTES)
}

fn read_unpacked_declared_small_file(
    pack_root: &Path,
    expected: &ModelPackFile,
    limit: u64,
) -> Result<Vec<u8>, ModelPackDirectoryInspectionError> {
    if expected.size_bytes > limit {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack runtime binding exceeds its control-file size budget",
        ));
    }
    let bytes = read_unpacked_file(pack_root, &expected.path, limit)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) != expected.size_bytes
        || !sha256_bytes(&bytes).eq_ignore_ascii_case(&expected.sha256)
    {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack runtime binding changed during verification",
        ));
    }
    Ok(bytes)
}

fn read_unpacked_file(
    pack_root: &Path,
    relative: &str,
    maximum_size: u64,
) -> Result<Vec<u8>, ModelPackDirectoryInspectionError> {
    let path = resolve_existing_unpack_path(pack_root, relative, false)?;
    let metadata = fs::metadata(&path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("read ModelPack file metadata: {error}"))
    })?;
    if !metadata.is_file() {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack control or binding path is not a file",
        ));
    }
    if metadata.len() > maximum_size {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack control or binding file exceeds its size budget",
        ));
    }
    let bytes = fs::read(&path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!(
            "read ModelPack control or binding file: {error}"
        ))
    })?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) != metadata.len() {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack file changed while it was read",
        ));
    }
    Ok(bytes)
}

fn declared_unpacked_directories(
    files: &BTreeSet<String>,
    limits: ModelPackLimits,
) -> Result<BTreeSet<String>, ModelPackDirectoryInspectionError> {
    let mut directories = BTreeSet::new();
    for file in files {
        let mut components = file.split('/').collect::<Vec<_>>();
        if components.len() > limits.max_depth {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack manifest exceeds the directory depth budget",
            ));
        }
        components.pop();
        while !components.is_empty() {
            if directories.insert(components.join("/"))
                && directories.len() > limits.max_directories
            {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack manifest exceeds the directory budget",
                ));
            }
            components.pop();
        }
    }
    if files
        .len()
        .checked_add(directories.len())
        .is_none_or(|entries| entries > limits.max_entries)
    {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack manifest exceeds the total entry budget",
        ));
    }
    Ok(directories)
}

fn collect_unpacked_files(
    pack_root: &Path,
    expected_directories: &BTreeSet<String>,
    limits: ModelPackLimits,
) -> Result<BTreeSet<String>, ModelPackDirectoryInspectionError> {
    let mut files = BTreeSet::new();
    let mut total_bytes = 0_u64;
    let mut directories = 0_usize;
    let mut entries = 0_usize;
    let mut pending_directories = vec![pack_root.to_owned()];

    while let Some(directory) = pending_directories.pop() {
        let directory_entries = fs::read_dir(&directory).map_err(|error| {
            ModelPackDirectoryInspectionError::io(format!("read ModelPack directory: {error}"))
        })?;
        for entry in directory_entries {
            let entry = entry.map_err(|error| {
                ModelPackDirectoryInspectionError::io(format!(
                    "enumerate ModelPack directory: {error}"
                ))
            })?;
            entries = entries.checked_add(1).ok_or_else(|| {
                ModelPackDirectoryInspectionError::invalid("ModelPack entry count overflow")
            })?;
            if entries > limits.max_entries {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack exceeds the total entry budget",
                ));
            }

            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|error| {
                ModelPackDirectoryInspectionError::io(format!("inspect ModelPack entry: {error}"))
            })?;
            if metadata_is_link_or_reparse(&metadata) {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "symbolic links and reparse points are forbidden in ModelPacks",
                ));
            }
            let canonical = fs::canonicalize(&path).map_err(|error| {
                ModelPackDirectoryInspectionError::io(format!(
                    "canonicalize ModelPack entry: {error}"
                ))
            })?;
            let relative = unpacked_relative_path(pack_root, &canonical)?;
            let depth = relative.split('/').count();
            if depth > limits.max_depth {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack exceeds the directory depth budget",
                ));
            }
            if metadata.is_dir() {
                directories = directories.checked_add(1).ok_or_else(|| {
                    ModelPackDirectoryInspectionError::invalid("ModelPack directory count overflow")
                })?;
                if directories > limits.max_directories {
                    return Err(ModelPackDirectoryInspectionError::invalid(
                        "ModelPack exceeds the directory budget",
                    ));
                }
                if !expected_directories.contains(&relative) {
                    return Err(ModelPackDirectoryInspectionError::invalid(
                        "ModelPack directory contains an undeclared directory",
                    ));
                }
                pending_directories.push(canonical);
                continue;
            }
            if !metadata.is_file() {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack entries must be regular files or directories",
                ));
            }
            if metadata.len() > limits.max_single_file_bytes {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack file exceeds the single-file size budget",
                ));
            }
            total_bytes = total_bytes.checked_add(metadata.len()).ok_or_else(|| {
                ModelPackDirectoryInspectionError::invalid("ModelPack total byte count overflow")
            })?;
            if total_bytes > limits.max_total_bytes {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack exceeds the total byte budget",
                ));
            }
            if files.len() >= limits.max_files || !files.insert(relative) {
                return Err(ModelPackDirectoryInspectionError::invalid(
                    "ModelPack has too many files or duplicate normalized paths",
                ));
            }
        }
    }

    Ok(files)
}

fn unpacked_relative_path(
    pack_root: &Path,
    canonical_path: &Path,
) -> Result<String, ModelPackDirectoryInspectionError> {
    let relative = canonical_path.strip_prefix(pack_root).map_err(|_| {
        ModelPackDirectoryInspectionError::invalid(
            "ModelPack path resolves outside the canonical pack root",
        )
    })?;
    let mut pieces = Vec::new();
    for component in relative.components() {
        let Component::Normal(component) = component else {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack path has a non-normal component",
            ));
        };
        let Some(component) = component.to_str() else {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack path must be valid UTF-8",
            ));
        };
        pieces.push(component);
    }
    let relative = pieces.join("/");
    validate_unpacked_relative_path(&relative)?;
    Ok(relative)
}

fn verify_unpacked_declared_file(
    pack_root: &Path,
    expected: &ModelPackFile,
    limits: ModelPackLimits,
) -> Result<(), ModelPackDirectoryInspectionError> {
    if expected.size_bytes > limits.max_single_file_bytes {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack manifest declares a file above the single-file budget",
        ));
    }
    let path = resolve_existing_unpack_path(pack_root, &expected.path, false)?;
    let metadata = fs::metadata(&path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("inspect declared ModelPack file: {error}"))
    })?;
    if !metadata.is_file() || metadata.len() != expected.size_bytes {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack declared file has an unexpected type or size",
        ));
    }
    let mut input = File::open(&path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("open declared ModelPack file: {error}"))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut actual_size = 0_u64;
    loop {
        let count = input.read(&mut buffer).map_err(|error| {
            ModelPackDirectoryInspectionError::io(format!("read declared ModelPack file: {error}"))
        })?;
        if count == 0 {
            break;
        }
        actual_size = actual_size
            .checked_add(u64::try_from(count).unwrap_or(u64::MAX))
            .ok_or_else(|| {
                ModelPackDirectoryInspectionError::invalid(
                    "ModelPack declared file byte count overflow",
                )
            })?;
        if actual_size > expected.size_bytes {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack declared file grew while it was verified",
            ));
        }
        hasher.update(&buffer[..count]);
    }
    if actual_size != expected.size_bytes
        || !lower_hex(hasher.finalize().as_ref()).eq_ignore_ascii_case(&expected.sha256)
    {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack declared file hash does not match the manifest",
        ));
    }
    Ok(())
}

fn resolve_existing_unpack_path(
    pack_root: &Path,
    relative: &str,
    expect_directory: bool,
) -> Result<PathBuf, ModelPackDirectoryInspectionError> {
    validate_unpacked_relative_path(relative)?;
    let mut path = pack_root.to_owned();
    for component in relative.split('/') {
        path.push(component);
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                ModelPackDirectoryInspectionError::invalid("ModelPack path does not exist")
            } else {
                ModelPackDirectoryInspectionError::io(format!("inspect ModelPack path: {error}"))
            }
        })?;
        if metadata_is_link_or_reparse(&metadata) {
            return Err(ModelPackDirectoryInspectionError::invalid(
                "ModelPack path crosses a symbolic link or reparse point",
            ));
        }
    }
    let canonical = fs::canonicalize(&path).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("canonicalize ModelPack path: {error}"))
    })?;
    if !canonical.starts_with(pack_root) {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack path resolves outside the canonical pack root",
        ));
    }
    let metadata = fs::metadata(&canonical).map_err(|error| {
        ModelPackDirectoryInspectionError::io(format!("inspect canonical ModelPack path: {error}"))
    })?;
    if expect_directory != metadata.is_dir() {
        return Err(ModelPackDirectoryInspectionError::invalid(
            "ModelPack path has an unexpected filesystem type",
        ));
    }
    Ok(canonical)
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

struct StagingDirectory(PathBuf);

impl Drop for StagingDirectory {
    fn drop(&mut self) {
        if self.0.exists() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// Installs an archive into `<install_root>/<pack_id>/<version>` after every
/// byte, license record, runtime declaration and path has been validated.
/// The installer never executes package content.
///
/// # Errors
///
/// Returns a stable [`ModelPackInstallError`] for malformed, untrusted,
/// over-budget or conflicting packages, or for filesystem failures.
pub fn install_model_pack(
    archive_path: &Path,
    install_root: &Path,
    trust_catalog: &ModelPackTrustCatalog,
    limits: ModelPackLimits,
) -> Result<InstalledModelPack, ModelPackInstallError> {
    let archive_file = File::open(archive_path).map_err(ModelPackInstallError::from)?;
    let mut archive = ZipArchive::new(archive_file).map_err(ModelPackInstallError::from)?;
    inspect_archive(&mut archive, limits)?;

    let manifest_bytes = read_control_file(&mut archive, MANIFEST_NAME, limits)?;
    let signature_bytes = read_control_file(&mut archive, SIGNATURE_NAME, limits)?;
    let manifest: ModelPackManifest = serde_json::from_slice(&manifest_bytes).map_err(|error| {
        ModelPackInstallError::new(ModelPackErrorCode::ManifestInvalid, error.to_string())
    })?;
    let signature: CatalogPin = serde_json::from_slice(&signature_bytes).map_err(|error| {
        ModelPackInstallError::new(ModelPackErrorCode::SignatureUntrusted, error.to_string())
    })?;

    validate_manifest(&manifest)?;
    let manifest_hash = sha256_bytes(&manifest_bytes);
    validate_catalog_pin(&signature, &manifest_hash, trust_catalog)?;
    validate_entry_set(&mut archive, &manifest)?;

    fs::create_dir_all(install_root).map_err(ModelPackInstallError::from)?;
    let staging_path = unique_staging_path(install_root, &manifest.pack_id, &manifest.version)?;
    fs::create_dir(&staging_path).map_err(ModelPackInstallError::from)?;
    let staging = StagingDirectory(staging_path);

    fs::write(staging.0.join(MANIFEST_NAME), &manifest_bytes)
        .map_err(ModelPackInstallError::from)?;
    fs::write(staging.0.join(SIGNATURE_NAME), &signature_bytes)
        .map_err(ModelPackInstallError::from)?;
    for expected in &manifest.files {
        extract_verified_file(&mut archive, expected, &staging.0)?;
    }

    let pack_root = install_root.join(&manifest.pack_id);
    fs::create_dir_all(&pack_root).map_err(ModelPackInstallError::from)?;
    ensure_direct_child(install_root, &pack_root)?;
    let destination = pack_root.join(&manifest.version);
    if destination.exists() {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::AlreadyInstalled,
            "the exact pack version is already installed",
        ));
    }
    fs::rename(&staging.0, &destination).map_err(ModelPackInstallError::from)?;

    Ok(InstalledModelPack {
        pack_id: manifest.pack_id,
        version: manifest.version,
        path: destination,
        manifest_sha256: manifest_hash,
        file_count: manifest.files.len(),
    })
}

fn ensure_direct_child(root: &Path, child: &Path) -> Result<(), ModelPackInstallError> {
    let canonical_root = fs::canonicalize(root).map_err(ModelPackInstallError::from)?;
    let canonical_child = fs::canonicalize(child).map_err(ModelPackInstallError::from)?;
    let relative = canonical_child.strip_prefix(&canonical_root).map_err(|_| {
        ModelPackInstallError::new(
            ModelPackErrorCode::PathTraversalBlocked,
            "install destination resolves outside its trusted root",
        )
    })?;
    if relative.components().count() != 1 {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::PathTraversalBlocked,
            "install destination is not a direct child of its trusted root",
        ));
    }
    Ok(())
}

fn inspect_archive(
    archive: &mut ZipArchive<File>,
    limits: ModelPackLimits,
) -> Result<(), ModelPackInstallError> {
    if archive.len() > limits.max_files.saturating_add(2) {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ArchiveLimitExceeded,
            "archive contains too many entries",
        ));
    }
    let mut names = BTreeSet::new();
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(ModelPackInstallError::from)?;
        validate_archive_name(file.name())?;
        if file.is_symlink() {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::LinkBlocked,
                "symbolic links are forbidden in ModelPack archives",
            ));
        }
        if file.is_dir() {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ArchiveInvalid,
                "directory entries are not permitted; directories are derived from files",
            ));
        }
        if file.encrypted() {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ArchiveInvalid,
                "encrypted entries are not supported",
            ));
        }
        if file.size() > limits.max_single_file_bytes {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ArchiveLimitExceeded,
                "an entry exceeds the single-file budget",
            ));
        }
        total = total.checked_add(file.size()).ok_or_else(|| {
            ModelPackInstallError::new(ModelPackErrorCode::ArchiveLimitExceeded, "size overflow")
        })?;
        if total > limits.max_total_bytes {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ArchiveLimitExceeded,
                "archive exceeds the expanded-size budget",
            ));
        }
        if !names.insert(file.name().to_owned()) {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ArchiveInvalid,
                "duplicate archive entry",
            ));
        }
    }
    Ok(())
}

fn validate_archive_name(name: &str) -> Result<(), ModelPackInstallError> {
    if name.is_empty() || name.contains('\\') || name.contains('\0') || name.contains(':') {
        return Err(path_error(name));
    }
    let path = Path::new(name);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(path_error(name));
    }
    Ok(())
}

fn path_error(name: &str) -> ModelPackInstallError {
    ModelPackInstallError::new(
        ModelPackErrorCode::PathTraversalBlocked,
        format!("unsafe archive path: {name}"),
    )
}

fn read_control_file(
    archive: &mut ZipArchive<File>,
    name: &str,
    limits: ModelPackLimits,
) -> Result<Vec<u8>, ModelPackInstallError> {
    let file = archive.by_name(name).map_err(ModelPackInstallError::from)?;
    if file.size() > limits.max_single_file_bytes {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ArchiveLimitExceeded,
            "control file exceeds budget",
        ));
    }
    let capacity = usize::try_from(file.size()).map_err(|_| {
        ModelPackInstallError::new(ModelPackErrorCode::ArchiveLimitExceeded, "file too large")
    })?;
    let mut bytes = Vec::with_capacity(capacity);
    file.take(limits.max_single_file_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(ModelPackInstallError::from)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limits.max_single_file_bytes {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ArchiveLimitExceeded,
            "expanded control file exceeds budget",
        ));
    }
    Ok(bytes)
}

fn validate_manifest(manifest: &ModelPackManifest) -> Result<(), ModelPackInstallError> {
    validate_manifest_identity(manifest)?;
    validate_runtime_policy(manifest)?;
    validate_license_matrix(&manifest.licenses)?;
    validate_manifest_files(manifest)
}

fn validate_manifest_identity(manifest: &ModelPackManifest) -> Result<(), ModelPackInstallError> {
    if manifest.schema_version != 1
        || !safe_pack_id(&manifest.pack_id)
        || !safe_identifier(&manifest.version)
        || manifest.tasks.is_empty()
        || manifest.languages.is_empty()
        || manifest.source.trim().is_empty()
        || manifest
            .known_limitations
            .iter()
            .any(|item| item.len() > 4096 || item.chars().any(char::is_control))
        || manifest.minimum_hardware.ram_mib == 0
    {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ManifestInvalid,
            "manifest identity, capability or hardware fields are invalid",
        ));
    }
    let allowed_tasks = ["brief-planning", "sfx", "music", "tts"];
    if manifest
        .tasks
        .iter()
        .any(|task| !allowed_tasks.contains(&task.as_str()))
        || manifest.tasks.iter().collect::<BTreeSet<_>>().len() != manifest.tasks.len()
        || manifest
            .languages
            .iter()
            .any(|language| !safe_language(language))
        || manifest.languages.iter().collect::<BTreeSet<_>>().len() != manifest.languages.len()
    {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ManifestInvalid,
            "task or language capability declarations are invalid",
        ));
    }
    Ok(())
}

fn safe_language(value: &str) -> bool {
    let (language, region) = value
        .split_once('-')
        .map_or((value, None), |(language, region)| (language, Some(region)));
    (2..=3).contains(&language.len())
        && language.bytes().all(|byte| byte.is_ascii_lowercase())
        && region.is_none_or(|region| {
            region.len() == 2 && region.bytes().all(|byte| byte.is_ascii_uppercase())
        })
}

fn safe_pack_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && (value.as_bytes()[0].is_ascii_lowercase() || value.as_bytes()[0].is_ascii_digit())
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

fn validate_runtime_policy(manifest: &ModelPackManifest) -> Result<(), ModelPackInstallError> {
    if manifest.runtime.protocol_version != 1
        || manifest.runtime.version.is_empty()
        || ![
            "python-3.11-worker",
            "python-3.12-worker",
            "llama-cpp-worker",
            "onnx-worker",
        ]
        .contains(&manifest.runtime.kind.as_str())
        || manifest.security.network != "none"
        || manifest.security.install_scripts != "forbidden"
        || manifest.security.write_scope != "job-staging-only"
    {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::RuntimeBlocked,
            "runtime or security policy is outside the offline whitelist",
        ));
    }
    validate_archive_name(&manifest.runtime.entrypoint)?;
    Ok(())
}

fn validate_license_matrix(licenses: &LicenseMatrix) -> Result<(), ModelPackInstallError> {
    for record in licenses.records() {
        if record.status != "approved" || record.identifier.trim().is_empty() {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::LicenseBlocked,
                "all code, weight, voice, dependency and output rights must be approved",
            ));
        }
        validate_archive_name(&record.evidence_path)?;
    }
    Ok(())
}

fn validate_manifest_files(manifest: &ModelPackManifest) -> Result<(), ModelPackInstallError> {
    let mut paths = BTreeSet::new();
    let mut normalized_paths = BTreeSet::new();
    let mut has_entrypoint = false;
    let mut declared_total = 0_u64;
    let allowed_roles = [
        "worker-entrypoint",
        "model",
        "runtime",
        "license",
        "notice",
        "schema",
        "voice",
    ];
    for file in &manifest.files {
        validate_archive_name(&file.path)?;
        if file.sha256.len() != 64 || !file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ManifestInvalid,
                "file hash is not SHA-256 hex",
            ));
        }
        if !allowed_roles.contains(&file.role.as_str())
            || !paths.insert(file.path.as_str())
            || !normalized_paths.insert(file.path.to_ascii_lowercase())
        {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ManifestInvalid,
                "file role is unknown or path is duplicated",
            ));
        }
        if file.path == manifest.runtime.entrypoint && file.role == "worker-entrypoint" {
            has_entrypoint = true;
        }
        declared_total = declared_total.checked_add(file.size_bytes).ok_or_else(|| {
            ModelPackInstallError::new(
                ModelPackErrorCode::ManifestInvalid,
                "declared size overflow",
            )
        })?;
    }
    let file_roles: BTreeMap<&str, &str> = manifest
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.role.as_str()))
        .collect();
    let license_paths = manifest
        .licenses
        .records()
        .into_iter()
        .map(|record| record.evidence_path.as_str());
    if !has_entrypoint
        || license_paths
            .into_iter()
            .any(|path| !matches!(file_roles.get(path).copied(), Some("license" | "notice")))
    {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ManifestInvalid,
            "entrypoint or license evidence is not declared with an allowed payload role",
        ));
    }
    let _ = manifest.minimum_hardware.vram_mib;
    let _ = declared_total;
    Ok(())
}

fn validate_catalog_pin(
    signature: &CatalogPin,
    manifest_hash: &str,
    trust_catalog: &ModelPackTrustCatalog,
) -> Result<(), ModelPackInstallError> {
    let catalog_hash = trust_catalog.get(&signature.key_id);
    if signature.schema_version != 1
        || signature.algorithm != "catalog-pinned-sha256-v1"
        || !signature
            .signed_manifest_sha256
            .eq_ignore_ascii_case(manifest_hash)
        || !catalog_hash.is_some_and(|hash| hash.eq_ignore_ascii_case(manifest_hash))
    {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::SignatureUntrusted,
            "manifest does not match an immutable offline catalog pin",
        ));
    }
    Ok(())
}

fn validate_entry_set(
    archive: &mut ZipArchive<File>,
    manifest: &ModelPackManifest,
) -> Result<(), ModelPackInstallError> {
    let mut expected: BTreeSet<&str> = manifest
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    expected.insert(MANIFEST_NAME);
    expected.insert(SIGNATURE_NAME);
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(ModelPackInstallError::from)?;
        if !expected.remove(file.name()) {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::ArchiveInvalid,
                "archive contains an undeclared payload",
            ));
        }
    }
    if !expected.is_empty() {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::ManifestInvalid,
            "manifest references missing payload files",
        ));
    }
    Ok(())
}

fn extract_verified_file(
    archive: &mut ZipArchive<File>,
    expected: &ModelPackFile,
    staging: &Path,
) -> Result<(), ModelPackInstallError> {
    let mut input = archive
        .by_name(&expected.path)
        .map_err(ModelPackInstallError::from)?;
    if input.size() != expected.size_bytes {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::HashMismatch,
            "declared and actual payload sizes differ",
        ));
    }
    let output_path = staging.join(&expected.path);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(ModelPackInstallError::from)?;
    }
    let mut output = File::create(&output_path).map_err(ModelPackInstallError::from)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024];
    let mut actual_size = 0_u64;
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(ModelPackInstallError::from)?;
        if count == 0 {
            break;
        }
        actual_size = actual_size
            .checked_add(u64::try_from(count).unwrap_or(u64::MAX))
            .ok_or_else(|| {
                ModelPackInstallError::new(
                    ModelPackErrorCode::ArchiveLimitExceeded,
                    "expanded payload size overflow",
                )
            })?;
        if actual_size > expected.size_bytes {
            return Err(ModelPackInstallError::new(
                ModelPackErrorCode::HashMismatch,
                "expanded payload exceeds its declared size",
            ));
        }
        hasher.update(&buffer[..count]);
        output
            .write_all(&buffer[..count])
            .map_err(ModelPackInstallError::from)?;
    }
    if actual_size != expected.size_bytes {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::HashMismatch,
            "expanded payload is shorter than its declared size",
        ));
    }
    output.sync_all().map_err(ModelPackInstallError::from)?;
    let actual_hash = lower_hex(hasher.finalize().as_ref());
    if !actual_hash.eq_ignore_ascii_case(&expected.sha256) {
        return Err(ModelPackInstallError::new(
            ModelPackErrorCode::HashMismatch,
            format!("payload hash mismatch: {}", expected.path),
        ));
    }
    Ok(())
}

fn safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        && value.as_bytes()[0].is_ascii_alphanumeric()
}

fn unique_staging_path(
    root: &Path,
    pack_id: &str,
    version: &str,
) -> Result<PathBuf, ModelPackInstallError> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| ModelPackInstallError::new(ModelPackErrorCode::Io, error.to_string()))?
        .as_nanos();
    Ok(root.join(format!(
        ".staging-{pack_id}-{version}-{}-{nonce}",
        std::process::id()
    )))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    lower_hex(Sha256::digest(bytes).as_ref())
}

fn lower_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(char::from(DIGITS[usize::from(byte >> 4)]));
        encoded.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    encoded
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use serde_json::json;

    use super::{
        ModelPackErrorCode, ModelPackRegistry, ModelPackSource, SFX_MODEL_PACK_ID, safe_identifier,
        validate_archive_name,
    };

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn rejects_unsafe_names_and_identifiers() {
        assert_eq!(
            validate_archive_name("../escape.bin")
                .expect_err("traversal must fail")
                .code(),
            ModelPackErrorCode::PathTraversalBlocked
        );
        assert!(validate_archive_name("files/model.bin").is_ok());
        assert!(!safe_identifier("../pack"));
        assert!(safe_identifier("vendor.safe-pack"));
    }

    #[test]
    fn repository_registry_resolves_the_local_sa3_registration_offline() {
        let repository = test_directory("local");
        let resolved = ModelPackRegistry::for_repository_root(&repository)
            .resolve(SFX_MODEL_PACK_ID)
            .expect("local registration");

        assert_eq!(resolved.pack_id(), SFX_MODEL_PACK_ID);
        assert_eq!(resolved.version(), "local-staging");
        assert_eq!(resolved.source(), ModelPackSource::LocalStaging);
        assert_eq!(
            resolved.root(),
            repository
                .join("offline-cache/staging")
                .join(SFX_MODEL_PACK_ID)
        );
        assert!(
            resolved
                .source_label()
                .contains("pending signed ModelPack promotion")
        );
    }

    #[test]
    fn promoted_registry_entry_takes_precedence_over_local_staging() {
        let repository = test_directory("promoted");
        let registry_root = repository.join("offline-cache/modelpacks");
        let install_dir = format!("packs/{SFX_MODEL_PACK_ID}/1.0.0");
        fs::create_dir_all(registry_root.join(&install_dir)).expect("installed pack directory");
        fs::write(
            registry_root.join("registry.v1.json"),
            serde_json::to_vec(&json!({
                "schema_version": 1,
                "packs": [{
                    "pack_id": SFX_MODEL_PACK_ID,
                    "version": "1.0.0",
                    "state": "installed",
                    "install_dir": install_dir
                }]
            }))
            .expect("registry JSON"),
        )
        .expect("registry file");

        let resolved = ModelPackRegistry::for_repository_root(&repository)
            .resolve(SFX_MODEL_PACK_ID)
            .expect("promoted pack");
        assert_eq!(resolved.source(), ModelPackSource::InstalledRegistry);
        assert_eq!(resolved.version(), "1.0.0");
        assert_eq!(resolved.root(), registry_root.join(install_dir));

        fs::remove_dir_all(repository).expect("remove registry fixture");
    }

    fn test_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "timbre-model-pack-{name}-{}-{}",
            std::process::id(),
            TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }
}
