//! Fail-closed local reference rights, path, identity, and hash admission.
//!
//! This adapter never decodes media or launches an external program.  Its byte reader is reached
//! only after the application service has validated ReferenceUse shape, resolved the unique
//! ProjectDocument asset, admitted rights/review, and confirmed that the live route can honor the
//! requested scope.

use std::{
    fs::{self, File, Metadata},
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};
use timbre_application::{
    ReferenceAssetFactsV1, ReferencePolicyFailure, ReferencePolicyFailureCode,
    ReferenceRightsReviewV1, ReferenceScope, ReferenceUsePolicyPort,
};

const MAX_REFERENCE_PATH_BYTES: usize = 512;
const MAX_REFERENCE_PATH_COMPONENTS: usize = 16;
const MAX_DIRECTORY_ENTRIES_PER_COMPONENT: usize = 4_096;
const MAX_REFERENCE_MEDIA_BYTES: u64 = 512 * 1024 * 1024;
const MAX_REFERENCE_HASH_DURATION: Duration = Duration::from_secs(30);
const HASH_BUFFER_BYTES: usize = 64 * 1024;

/// Narrow trusted resolver for the ProjectDocument-bound rights record and scope-specific review
/// evidence.  It returns a path-free fingerprint only after confirming that the requested use is
/// allowed.  Current production composition deliberately installs the unavailable variant.
pub trait ReferenceRightsResolver: Send + Sync {
    fn admit(
        &self,
        asset: &ReferenceAssetFactsV1,
        scope: ReferenceScope,
    ) -> Result<ReferenceRightsReviewV1, ReferencePolicyFailure>;
}

/// Current production fail-closed authority: this repository has no trusted material-rights
/// aggregate wired into ProjectDocument execution yet.
#[derive(Debug, Default)]
pub struct UnavailableReferenceRightsResolver;

impl ReferenceRightsResolver for UnavailableReferenceRightsResolver {
    fn admit(
        &self,
        _asset: &ReferenceAssetFactsV1,
        _scope: ReferenceScope,
    ) -> Result<ReferenceRightsReviewV1, ReferencePolicyFailure> {
        Err(ReferencePolicyFailure::new(
            ReferencePolicyFailureCode::RightsUnavailable,
            "reference_use.rights_record_id",
            "trusted reference rights and scope review records are unavailable",
        ))
    }
}

/// Filesystem adapter rooted at the production data directory (or a system-temp test root).  It
/// does not accept arbitrary caller-provided absolute paths.
#[derive(Clone)]
pub struct FilesystemReferenceUsePolicy {
    project_root: PathBuf,
    rights: Arc<dyn ReferenceRightsResolver>,
}

impl std::fmt::Debug for FilesystemReferenceUsePolicy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FilesystemReferenceUsePolicy")
            .finish_non_exhaustive()
    }
}

impl FilesystemReferenceUsePolicy {
    #[must_use]
    pub fn new(project_root: impl Into<PathBuf>, rights: Arc<dyn ReferenceRightsResolver>) -> Self {
        Self {
            project_root: project_root.into(),
            rights,
        }
    }

    fn verify_media_identity(
        &self,
        asset: &ReferenceAssetFactsV1,
    ) -> Result<(), ReferencePolicyFailure> {
        let root = canonical_regular_directory(&self.project_root)?;
        let relative = strict_relative_reference_path(asset.relative_path())?;
        let file_path = resolve_exact_regular_file(&root, &relative)?;
        let initial_metadata = regular_file_metadata(&file_path)?;
        if initial_metadata.len() > MAX_REFERENCE_MEDIA_BYTES {
            return Err(integrity_failure(
                "reference media exceeds the bounded hash budget",
            ));
        }
        let mut file = File::open(&file_path).map_err(|_| {
            integrity_failure("reference media cannot be opened for identity verification")
        })?;
        let opened_metadata = file
            .metadata()
            .map_err(|_| integrity_failure("reference media identity cannot be rechecked"))?;
        if !opened_metadata.is_file() || opened_metadata.len() != initial_metadata.len() {
            return Err(integrity_failure(
                "reference media changed before bounded hash verification",
            ));
        }
        // Re-check the namespace after opening. A symlink/reparse replacement or case alias is
        // rejected rather than being treated as an acceptable equivalent path.
        let rechecked_path = resolve_exact_regular_file(&root, &relative)?;
        let rechecked_file = File::open(&rechecked_path)
            .map_err(|_| path_failure("reference path identity cannot be re-opened"))?;
        if rechecked_path != file_path || !same_regular_file_identity(&file, &rechecked_file) {
            return Err(path_failure(
                "reference path identity changed during verification",
            ));
        }
        let actual = bounded_sha256(&mut file, opened_metadata.len())?;
        let final_path = resolve_exact_regular_file(&root, &relative)?;
        let final_file = File::open(&final_path).map_err(|_| {
            integrity_failure("reference media identity cannot be re-opened after hashing")
        })?;
        if !same_regular_file_identity(&file, &final_file) {
            return Err(integrity_failure(
                "reference media identity changed during bounded hash verification",
            ));
        }
        if actual != asset.media_sha256() {
            return Err(integrity_failure(
                "reference media hash does not match the ProjectDocument identity",
            ));
        }
        Ok(())
    }
}

impl ReferenceUsePolicyPort for FilesystemReferenceUsePolicy {
    fn admit_rights_and_review(
        &self,
        asset: &ReferenceAssetFactsV1,
        scope: ReferenceScope,
    ) -> Result<ReferenceRightsReviewV1, ReferencePolicyFailure> {
        self.rights.admit(asset, scope)
    }

    fn verify_path_and_hash(
        &self,
        asset: &ReferenceAssetFactsV1,
        scope: ReferenceScope,
        review: &ReferenceRightsReviewV1,
    ) -> Result<(), ReferencePolicyFailure> {
        if scope == ReferenceScope::None {
            return Err(ReferencePolicyFailure::new(
                ReferencePolicyFailureCode::ScopeNotApproved,
                "reference_use.scope",
                "reference path verification is invalid for reference_scope=none",
            ));
        }
        review.validate().map_err(|_| {
            ReferencePolicyFailure::new(
                ReferencePolicyFailureCode::ScopeNotApproved,
                "reference_use.review",
                "trusted reference review evidence is invalid",
            )
        })?;
        self.verify_media_identity(asset)
    }
}

fn canonical_regular_directory(path: &Path) -> Result<PathBuf, ReferencePolicyFailure> {
    if !path.is_absolute() {
        return Err(path_failure(
            "configured reference project root is not absolute",
        ));
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| path_failure("configured reference project root cannot be inspected"))?;
    if metadata_is_link_or_reparse(&metadata) || !metadata.is_dir() {
        return Err(path_failure(
            "configured reference project root is not a regular directory",
        ));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|_| path_failure("configured reference project root cannot be canonicalized"))?;
    let canonical_metadata = fs::symlink_metadata(&canonical)
        .map_err(|_| path_failure("configured reference project root cannot be rechecked"))?;
    if metadata_is_link_or_reparse(&canonical_metadata) || !canonical_metadata.is_dir() {
        return Err(path_failure(
            "configured reference project root changed during validation",
        ));
    }
    Ok(canonical)
}

fn strict_relative_reference_path(value: &str) -> Result<PathBuf, ReferencePolicyFailure> {
    if value.is_empty()
        || value.len() > MAX_REFERENCE_PATH_BYTES
        || !value.is_ascii()
        || value.chars().any(char::is_control)
        || value.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
        || value.starts_with('/')
        || value.ends_with('/')
    {
        return Err(path_failure(
            "reference path is not a bounded ASCII project-relative path",
        ));
    }
    let components = value.split('/').collect::<Vec<_>>();
    if components.is_empty()
        || components.len() > MAX_REFERENCE_PATH_COMPONENTS
        || components
            .iter()
            .any(|component| !safe_component(component))
    {
        return Err(path_failure(
            "reference path contains an unsafe project-relative component",
        ));
    }
    let path = PathBuf::from(value);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::Prefix(_)
                    | Component::RootDir
                    | Component::CurDir
                    | Component::ParentDir
            )
        })
    {
        return Err(path_failure(
            "reference path escapes the project-root namespace",
        ));
    }
    Ok(path)
}

fn safe_component(component: &&str) -> bool {
    !component.is_empty()
        && !matches!(*component, "." | "..")
        && !component.ends_with([' ', '.'])
        && !is_windows_device_name(component)
        && component
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn is_windows_device_name(component: &str) -> bool {
    let stem = component
        .split_once('.')
        .map_or(component, |(candidate, _)| candidate)
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem
            .strip_prefix("COM")
            .is_some_and(|value| value.len() == 1 && matches!(value.as_bytes()[0], b'1'..=b'9'))
        || stem
            .strip_prefix("LPT")
            .is_some_and(|value| value.len() == 1 && matches!(value.as_bytes()[0], b'1'..=b'9'))
}

fn resolve_exact_regular_file(
    root: &Path,
    relative: &Path,
) -> Result<PathBuf, ReferencePolicyFailure> {
    let mut current = root.to_path_buf();
    let components = relative
        .components()
        .map(|component| match component {
            Component::Normal(value) => value
                .to_str()
                .ok_or_else(|| path_failure("reference path contains non-Unicode component")),
            _ => Err(path_failure("reference path has an unsafe component")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (index, component) in components.iter().enumerate() {
        let exact = exact_child(&current, component)?;
        let metadata = fs::symlink_metadata(&exact)
            .map_err(|_| path_failure("reference path component cannot be inspected"))?;
        let final_component = index + 1 == components.len();
        if metadata_is_link_or_reparse(&metadata)
            || (final_component && !metadata.is_file())
            || (!final_component && !metadata.is_dir())
        {
            return Err(path_failure(
                "reference path contains a link, reparse point, or special file",
            ));
        }
        current = exact;
    }
    let canonical = fs::canonicalize(&current)
        .map_err(|_| path_failure("reference path cannot be canonicalized"))?;
    if !canonical.starts_with(root) {
        return Err(path_failure(
            "reference path escapes the configured project root",
        ));
    }
    regular_file_metadata(&canonical)?;
    Ok(canonical)
}

fn exact_child(parent: &Path, expected: &str) -> Result<PathBuf, ReferencePolicyFailure> {
    let entries = fs::read_dir(parent)
        .map_err(|_| path_failure("reference directory cannot be enumerated"))?;
    let mut exact = None;
    let mut count = 0_usize;
    let mut case_alias = false;
    for entry in entries {
        let entry = entry.map_err(|_| path_failure("reference directory entry cannot be read"))?;
        count += 1;
        if count > MAX_DIRECTORY_ENTRIES_PER_COMPONENT {
            return Err(path_failure(
                "reference directory exceeds the bounded entry budget",
            ));
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| path_failure("reference directory contains a non-Unicode name"))?;
        if name.eq_ignore_ascii_case(expected) {
            if name != expected {
                case_alias = true;
            } else if exact.replace(entry.path()).is_some() {
                return Err(path_failure(
                    "reference path has duplicate exact directory entries",
                ));
            }
        }
    }
    if case_alias {
        return Err(path_failure(
            "reference path case does not exactly match the ProjectDocument",
        ));
    }
    exact.ok_or_else(|| path_failure("reference asset path is absent from the project root"))
}

fn regular_file_metadata(path: &Path) -> Result<Metadata, ReferencePolicyFailure> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| path_failure("reference media cannot be inspected"))?;
    if metadata_is_link_or_reparse(&metadata) || !metadata.is_file() {
        return Err(path_failure("reference media is not a regular file"));
    }
    Ok(metadata)
}

/// Compares OS-level file identity instead of accepting the same spelling of a path as proof.
/// Platforms without a stable identity primitive fail closed: reference admission must not rely on
/// timestamps, lengths, or a canonical path string alone.
fn same_regular_file_identity(first: &File, second: &File) -> bool {
    #[cfg(windows)]
    {
        let Ok(first) = winapi_util::file::information(first) else {
            return false;
        };
        let Ok(second) = winapi_util::file::information(second) else {
            return false;
        };
        first.volume_serial_number() == second.volume_serial_number()
            && first.file_index() == second.file_index()
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;

        let Ok(first) = first.metadata() else {
            return false;
        };
        let Ok(second) = second.metadata() else {
            return false;
        };
        first.dev() == second.dev() && first.ino() == second.ino()
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (first, second);
        false
    }
}

fn bounded_sha256(file: &mut File, expected_length: u64) -> Result<String, ReferencePolicyFailure> {
    if expected_length > MAX_REFERENCE_MEDIA_BYTES {
        return Err(integrity_failure(
            "reference media exceeds the bounded hash budget",
        ));
    }
    let started = Instant::now();
    let mut remaining = MAX_REFERENCE_MEDIA_BYTES
        .checked_add(1)
        .expect("bounded media budget");
    let mut observed = 0_u64;
    let mut buffer = [0_u8; HASH_BUFFER_BYTES];
    let mut hasher = Sha256::new();
    loop {
        if started.elapsed() > MAX_REFERENCE_HASH_DURATION {
            return Err(integrity_failure(
                "reference media hash verification exceeded its time budget",
            ));
        }
        let limit = usize::try_from(remaining.min(HASH_BUFFER_BYTES as u64))
            .expect("bounded hash buffer length");
        let read = file.read(&mut buffer[..limit]).map_err(|_| {
            integrity_failure("reference media cannot be read for hash verification")
        })?;
        if read == 0 {
            break;
        }
        observed = observed
            .checked_add(u64::try_from(read).expect("buffer read fits u64"))
            .ok_or_else(|| integrity_failure("reference media length overflow"))?;
        if observed > MAX_REFERENCE_MEDIA_BYTES {
            return Err(integrity_failure(
                "reference media exceeds the bounded hash budget",
            ));
        }
        remaining = remaining
            .checked_sub(u64::try_from(read).expect("buffer read fits u64"))
            .ok_or_else(|| integrity_failure("reference media exceeds the bounded hash budget"))?;
        hasher.update(&buffer[..read]);
    }
    if observed != expected_length {
        return Err(integrity_failure(
            "reference media changed during hash verification",
        ));
    }
    Ok(hex_lower(hasher.finalize().as_ref()))
}

fn metadata_is_link_or_reparse(metadata: &Metadata) -> bool {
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

fn hex_lower(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(TABLE[usize::from(byte >> 4)] as char);
        output.push(TABLE[usize::from(byte & 0x0f)] as char);
    }
    output
}

fn path_failure(guidance: impl Into<String>) -> ReferencePolicyFailure {
    ReferencePolicyFailure::new(
        ReferencePolicyFailureCode::PathUnsafe,
        "reference_use.asset_path",
        guidance,
    )
}

fn integrity_failure(guidance: impl Into<String>) -> ReferencePolicyFailure {
    ReferencePolicyFailure::new(
        ReferencePolicyFailureCode::IntegrityMismatch,
        "reference_use.media_sha256",
        guidance,
    )
}

#[cfg(test)]
mod tests {
    use std::{
        fs::{self, File},
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicU64, Ordering},
        },
    };

    use sha2::{Digest, Sha256};
    use timbre_application::{
        ReferenceAssetFactsV1, ReferencePolicyFailureCode, ReferenceRightsReviewV1, ReferenceScope,
        ReferenceUsePolicyPort,
    };
    use timbre_domain::{
        AssetId, ProjectAsset, ProjectAssetKind, ProjectDocument, ProjectId, RightsRecordId,
    };

    use super::{
        FilesystemReferenceUsePolicy, ReferenceRightsResolver, same_regular_file_identity,
        strict_relative_reference_path,
    };

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[derive(Debug)]
    struct ApprovedRights;

    impl ReferenceRightsResolver for ApprovedRights {
        fn admit(
            &self,
            _asset: &ReferenceAssetFactsV1,
            _scope: ReferenceScope,
        ) -> Result<ReferenceRightsReviewV1, timbre_application::ReferencePolicyFailure> {
            ReferenceRightsReviewV1::new("b".repeat(64)).map_err(|_| unreachable!())
        }
    }

    fn root(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "timbre-batch3-reference-policy-{name}-{}-{}",
            std::process::id(),
            TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir_all(&path).expect("temporary reference root");
        path
    }

    fn hash(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn facts(relative_path: &str, bytes: &[u8]) -> ReferenceAssetFactsV1 {
        let asset_id = AssetId::parse("550e8400-e29b-41d4-a716-446655440001").expect("asset id");
        let mut document = ProjectDocument::empty(
            ProjectId::parse("550e8400-e29b-41d4-a716-446655440000").expect("project id"),
            "Reference fixture",
            "2026-01-01T00:00:00Z",
        )
        .expect("document");
        document
            .upsert_asset(
                ProjectAsset::new(
                    asset_id.clone(),
                    ProjectAssetKind::Source,
                    relative_path,
                    hash(bytes),
                    RightsRecordId::parse("550e8400-e29b-41d4-a716-446655440002")
                        .expect("rights id"),
                    1,
                    48_000,
                )
                .expect("asset"),
                "2026-01-01T00:00:01Z",
            )
            .expect("insert asset");
        ReferenceAssetFactsV1::from_project_document(&document, &asset_id).expect("asset facts")
    }

    #[test]
    fn hashes_only_regular_exact_case_project_relative_file() {
        let root = root("regular");
        fs::create_dir(root.join("assets")).expect("asset directory");
        let bytes = b"not decoded audio bytes";
        fs::write(root.join("assets/reference.bin"), bytes).expect("fixture bytes");
        let policy = FilesystemReferenceUsePolicy::new(&root, Arc::new(ApprovedRights));
        let facts = facts("assets/reference.bin", bytes);
        let review = policy
            .admit_rights_and_review(&facts, ReferenceScope::TimbreOnly)
            .expect("rights before path");
        policy
            .verify_path_and_hash(&facts, ReferenceScope::TimbreOnly, &review)
            .expect("bounded stream hash");
        fs::remove_dir_all(root).expect("remove temp fixture");
    }

    #[test]
    fn rejects_traversal_case_and_hash_mutation_without_path_leak() {
        let root = root("unsafe");
        fs::create_dir(root.join("assets")).expect("asset directory");
        let bytes = b"immutable fixture";
        fs::write(root.join("assets/reference.bin"), bytes).expect("fixture bytes");
        let policy = FilesystemReferenceUsePolicy::new(&root, Arc::new(ApprovedRights));
        let review = ReferenceRightsReviewV1::new("b".repeat(64)).expect("review");

        let error =
            strict_relative_reference_path("../outside.bin").expect_err("traversal blocked");
        assert_eq!(error.code, ReferencePolicyFailureCode::PathUnsafe);
        assert!(!error.guidance.contains(root.to_string_lossy().as_ref()));

        let wrong_case = facts("assets/REFERENCE.bin", bytes);
        let error = policy
            .verify_path_and_hash(&wrong_case, ReferenceScope::TimbreOnly, &review)
            .expect_err("case alias blocked");
        assert_eq!(error.code, ReferencePolicyFailureCode::PathUnsafe);

        fs::write(root.join("assets/reference.bin"), b"immutable fixture+")
            .expect("mutate bytes by exactly one byte");
        let original = facts("assets/reference.bin", bytes);
        let error = policy
            .verify_path_and_hash(&original, ReferenceScope::TimbreOnly, &review)
            .expect_err("exact/+1 identity mismatch blocked");
        assert_eq!(error.code, ReferencePolicyFailureCode::IntegrityMismatch);
        fs::remove_dir_all(root).expect("remove temp fixture");
    }

    #[test]
    fn rejects_absolute_traversal_device_ads_case_nfc_and_special_path_spellings() {
        for value in [
            "/absolute/reference.bin",
            "C:/absolute/reference.bin",
            "../outside.bin",
            "assets/../outside.bin",
            "assets//reference.bin",
            "assets\\reference.bin",
            "assets/reference.bin:alternate",
            "assets/reference.",
            "assets/reference ",
            "CON",
            "assets/COM1.bin",
            "assets/réference.bin",
        ] {
            let error = strict_relative_reference_path(value)
                .expect_err("unsafe path spelling must fail before media open");
            assert_eq!(
                error.code,
                ReferencePolicyFailureCode::PathUnsafe,
                "{value}"
            );
            assert!(!error.guidance.contains(value));
        }
    }

    #[test]
    fn file_identity_never_uses_a_path_spelling_as_its_authority() {
        let root = root("identity");
        let first_path = root.join("first.bin");
        let second_path = root.join("second.bin");
        fs::write(&first_path, b"first file").expect("first fixture");
        fs::write(&second_path, b"second file").expect("second fixture");
        let first = File::open(&first_path).expect("open first fixture");
        let first_again = File::open(&first_path).expect("re-open first fixture");
        let second = File::open(&second_path).expect("open second fixture");

        assert!(same_regular_file_identity(&first, &first_again));
        assert!(!same_regular_file_identity(&first, &second));

        drop((first, first_again, second));
        fs::remove_dir_all(root).expect("remove temp fixture");
    }
}
