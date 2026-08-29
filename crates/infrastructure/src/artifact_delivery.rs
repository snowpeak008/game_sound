use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use sha2::{Digest, Sha256};
use timbre_application::{
    ArtifactConflictPolicy, ArtifactDeliveryError, ArtifactDeliveryPort, ArtifactDeliveryRequest,
    DeliveredArtifact,
};

static DELIVERY_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct FilesystemArtifactDelivery {
    roots: BTreeMap<String, PathBuf>,
}

impl FilesystemArtifactDelivery {
    /// Registers one trusted controller output root.
    ///
    /// # Errors
    ///
    /// Returns an error unless the identifier is safe and the root is an absolute,
    /// creatable directory.
    pub fn single(
        root_id: impl Into<String>,
        root: impl Into<PathBuf>,
    ) -> Result<Self, ArtifactDeliveryError> {
        let root_id = root_id.into();
        validate_root_id(&root_id)?;
        let root = root.into();
        if !root.is_absolute() {
            return Err(ArtifactDeliveryError::InvalidRequest(format!(
                "artifact delivery root must be absolute: {}",
                root.display()
            )));
        }
        fs::create_dir_all(&root).map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "create artifact delivery root {}: {error}",
                root.display()
            ))
        })?;
        let canonical_root = fs::canonicalize(&root).map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "canonicalize artifact delivery root {}: {error}",
                root.display()
            ))
        })?;
        Ok(Self {
            roots: BTreeMap::from([(root_id, canonical_root)]),
        })
    }

    #[must_use]
    pub fn root_ids(&self) -> Vec<String> {
        self.roots.keys().cloned().collect()
    }

    fn deliver_inner(
        &self,
        source_path: &Path,
        request: &ArtifactDeliveryRequest,
        expected_bytes: u64,
        expected_sha256: &str,
    ) -> Result<DeliveredArtifact, ArtifactDeliveryError> {
        request
            .validate()
            .map_err(|error| ArtifactDeliveryError::InvalidRequest(error.to_string()))?;
        let root = self
            .roots
            .get(&request.root_id)
            .ok_or_else(|| ArtifactDeliveryError::UnknownRoot(request.root_id.clone()))?;
        let source = fs::canonicalize(source_path).map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "canonicalize generated artifact {}: {error}",
                source_path.display()
            ))
        })?;
        if !source.is_file() {
            return Err(ArtifactDeliveryError::InvalidRequest(format!(
                "generated artifact is not a regular file: {}",
                source.display()
            )));
        }

        let relative_path = normalized_relative_path(&request.relative_path);
        let file_name = relative_path.file_name().ok_or_else(|| {
            ArtifactDeliveryError::InvalidRequest(
                "artifact delivery target has no file name".to_owned(),
            )
        })?;
        let parent = relative_path.parent().unwrap_or_else(|| Path::new(""));
        let canonical_parent = prepare_delivery_parent(root, parent, &request.root_id)?;
        let destination = canonical_parent.join(file_name);
        if request.conflict_policy == ArtifactConflictPolicy::Fail && destination.exists() {
            return Err(ArtifactDeliveryError::Conflict(destination));
        }

        let staging_path = unique_sibling_path(&destination, "staging");
        let result = (|| {
            copy_to_staging(&source, &staging_path)?;
            verify_fingerprint(&staging_path, expected_bytes, expected_sha256)?;
            commit_staging(&staging_path, &destination, request.conflict_policy)?;
            Ok(DeliveredArtifact {
                root_id: request.root_id.clone(),
                relative_path: relative_path_to_contract(&relative_path),
                path: destination,
                bytes: expected_bytes,
                sha256: expected_sha256.to_ascii_lowercase(),
            })
        })();
        if result.is_err() {
            let _ = fs::remove_file(&staging_path);
        }
        result
    }
}

impl ArtifactDeliveryPort for FilesystemArtifactDelivery {
    fn deliver(
        &self,
        source_path: &Path,
        request: &ArtifactDeliveryRequest,
        expected_bytes: u64,
        expected_sha256: &str,
    ) -> Result<DeliveredArtifact, ArtifactDeliveryError> {
        self.deliver_inner(source_path, request, expected_bytes, expected_sha256)
    }
}

fn validate_root_id(root_id: &str) -> Result<(), ArtifactDeliveryError> {
    if root_id.is_empty()
        || root_id.len() > 64
        || !root_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(ArtifactDeliveryError::InvalidRequest(
            "artifact delivery root id must be a 1-64 byte ASCII token".to_owned(),
        ));
    }
    Ok(())
}

fn normalized_relative_path(value: &str) -> PathBuf {
    value
        .replace('\\', "/")
        .split('/')
        .fold(PathBuf::new(), |path, component| path.join(component))
}

fn relative_path_to_contract(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn prepare_delivery_parent(
    root: &Path,
    relative_parent: &Path,
    root_id: &str,
) -> Result<PathBuf, ArtifactDeliveryError> {
    let mut parent = root.to_owned();
    for component in relative_parent.components() {
        let candidate = parent.join(component.as_os_str());
        match fs::create_dir(&candidate) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(ArtifactDeliveryError::Io(format!(
                    "create artifact delivery directory {}: {error}",
                    candidate.display()
                )));
            }
        }
        let canonical = fs::canonicalize(&candidate).map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "canonicalize artifact delivery directory {}: {error}",
                candidate.display()
            ))
        })?;
        if !canonical.starts_with(root) || !canonical.is_dir() {
            return Err(ArtifactDeliveryError::InvalidRequest(format!(
                "artifact delivery path escapes registered root {root_id}"
            )));
        }
        parent = canonical;
    }
    Ok(parent)
}

fn copy_to_staging(source: &Path, staging: &Path) -> Result<(), ArtifactDeliveryError> {
    let mut source_file = File::open(source).map_err(|error| {
        ArtifactDeliveryError::Io(format!(
            "open generated artifact {}: {error}",
            source.display()
        ))
    })?;
    let mut staging_file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(staging)
        .map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "create artifact delivery staging file {}: {error}",
                staging.display()
            ))
        })?;
    io::copy(&mut source_file, &mut staging_file).map_err(|error| {
        ArtifactDeliveryError::Io(format!(
            "copy generated artifact into staging {}: {error}",
            staging.display()
        ))
    })?;
    staging_file.flush().map_err(|error| {
        ArtifactDeliveryError::Io(format!(
            "flush artifact delivery staging file {}: {error}",
            staging.display()
        ))
    })?;
    staging_file.sync_all().map_err(|error| {
        ArtifactDeliveryError::Io(format!(
            "sync artifact delivery staging file {}: {error}",
            staging.display()
        ))
    })
}

fn verify_fingerprint(
    path: &Path,
    expected_bytes: u64,
    expected_sha256: &str,
) -> Result<(), ArtifactDeliveryError> {
    if expected_sha256.len() != 64 || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(ArtifactDeliveryError::Integrity(
            "generated artifact has an invalid expected SHA-256".to_owned(),
        ));
    }
    let actual_bytes = fs::metadata(path)
        .map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "read artifact delivery staging metadata {}: {error}",
                path.display()
            ))
        })?
        .len();
    if actual_bytes != expected_bytes {
        return Err(ArtifactDeliveryError::Integrity(format!(
            "artifact delivery byte mismatch: expected {expected_bytes}, received {actual_bytes}"
        )));
    }
    let actual_sha256 = sha256_file(path)?;
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err(ArtifactDeliveryError::Integrity(format!(
            "artifact delivery SHA-256 mismatch: expected {}, received {actual_sha256}",
            expected_sha256.to_ascii_lowercase()
        )));
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, ArtifactDeliveryError> {
    let mut file = File::open(path).map_err(|error| {
        ArtifactDeliveryError::Io(format!(
            "open artifact delivery staging file {} for hashing: {error}",
            path.display()
        ))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "hash artifact delivery staging file {}: {error}",
                path.display()
            ))
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn commit_staging(
    staging: &Path,
    destination: &Path,
    policy: ArtifactConflictPolicy,
) -> Result<(), ArtifactDeliveryError> {
    match policy {
        ArtifactConflictPolicy::Fail => commit_without_replace(staging, destination),
        ArtifactConflictPolicy::Replace => replace_from_staging(staging, destination),
    }
}

#[cfg(windows)]
fn commit_without_replace(staging: &Path, destination: &Path) -> Result<(), ArtifactDeliveryError> {
    // Windows rename does not replace an existing destination. Because staging is
    // a sibling, this is an atomic same-volume commit without requiring hard-link
    // support from the controller's filesystem.
    fs::rename(staging, destination).map_err(|error| {
        if destination.exists() {
            ArtifactDeliveryError::Conflict(destination.to_owned())
        } else {
            ArtifactDeliveryError::Io(format!(
                "commit artifact delivery target {}: {error}",
                destination.display()
            ))
        }
    })
}

#[cfg(not(windows))]
fn commit_without_replace(staging: &Path, destination: &Path) -> Result<(), ArtifactDeliveryError> {
    // POSIX rename replaces an existing target, so create the destination link
    // exclusively and then remove the staging name.
    fs::hard_link(staging, destination)
        .map_err(|error| {
            if destination.exists() {
                ArtifactDeliveryError::Conflict(destination.to_owned())
            } else {
                ArtifactDeliveryError::Io(format!(
                    "commit artifact delivery target {}: {error}",
                    destination.display()
                ))
            }
        })
        .and_then(|()| {
            fs::remove_file(staging).map_err(|error| {
                ArtifactDeliveryError::Io(format!(
                    "remove committed artifact staging link {}: {error}",
                    staging.display()
                ))
            })
        })
}

fn replace_from_staging(staging: &Path, destination: &Path) -> Result<(), ArtifactDeliveryError> {
    if !destination.exists() {
        return fs::rename(staging, destination).map_err(|error| {
            ArtifactDeliveryError::Io(format!(
                "commit artifact delivery target {}: {error}",
                destination.display()
            ))
        });
    }
    let backup = unique_sibling_path(destination, "backup");
    fs::rename(destination, &backup).map_err(|error| {
        ArtifactDeliveryError::Io(format!(
            "stage previous artifact delivery target {}: {error}",
            destination.display()
        ))
    })?;
    if let Err(error) = fs::rename(staging, destination) {
        let restore_error = fs::rename(&backup, destination).err();
        return Err(ArtifactDeliveryError::Io(match restore_error {
            Some(restore_error) => format!(
                "commit artifact delivery target {}: {error}; restore previous target: {restore_error}",
                destination.display()
            ),
            None => format!(
                "commit artifact delivery target {}: {error}",
                destination.display()
            ),
        }));
    }
    // The verified destination is already committed. Backup cleanup is best
    // effort so an antivirus race cannot turn a successful delivery into a
    // reported failure whose retry would then conflict with the committed file.
    let _ = fs::remove_file(&backup);
    Ok(())
}

fn unique_sibling_path(destination: &Path, role: &str) -> PathBuf {
    let sequence = DELIVERY_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let file_name = destination
        .file_name()
        .map_or_else(|| "artifact".into(), |name| name.to_string_lossy());
    destination.with_file_name(format!(
        ".{file_name}.timbre-{role}-{}-{sequence}",
        std::process::id()
    ))
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    #[cfg(windows)]
    use std::os::windows::fs::symlink_dir;

    use timbre_application::{
        ArtifactConflictPolicy, ArtifactDeliveryError, ArtifactDeliveryPort,
        ArtifactDeliveryRequest,
    };

    use super::{FilesystemArtifactDelivery, replace_from_staging, sha256_file};

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "timbre-artifact-delivery-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create delivery test root");
        root
    }

    fn request(policy: ArtifactConflictPolicy) -> ArtifactDeliveryRequest {
        ArtifactDeliveryRequest {
            root_id: "controller".to_owned(),
            relative_path: "audio/background/theme.wav".to_owned(),
            conflict_policy: policy,
        }
    }

    #[test]
    fn safe_delivery_verifies_and_commits_below_registered_root() {
        let root = root("success");
        let source = root.join("source.wav");
        fs::write(&source, b"verified-wave-bytes").expect("source file");
        let sha256 = sha256_file(&source).expect("source hash");
        let delivery = FilesystemArtifactDelivery::single("controller", root.join("exports"))
            .expect("delivery adapter");

        let artifact = delivery
            .deliver(&source, &request(ArtifactConflictPolicy::Fail), 19, &sha256)
            .expect("deliver artifact");

        assert_eq!(artifact.relative_path, "audio/background/theme.wav");
        assert_eq!(
            fs::read(&artifact.path).expect("delivered bytes"),
            b"verified-wave-bytes"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn conflict_fails_closed_and_replace_commits_the_new_artifact() {
        let root = root("conflict");
        let source = root.join("source.wav");
        fs::write(&source, b"new-wave").expect("source file");
        let sha256 = sha256_file(&source).expect("source hash");
        let delivery = FilesystemArtifactDelivery::single("controller", root.join("exports"))
            .expect("delivery adapter");
        let target = root.join("exports/audio/background/theme.wav");
        fs::create_dir_all(target.parent().expect("target parent")).expect("target directory");
        fs::write(&target, b"old-wave").expect("old target");

        let error = delivery
            .deliver(&source, &request(ArtifactConflictPolicy::Fail), 8, &sha256)
            .expect_err("conflict must fail");
        assert!(matches!(error, ArtifactDeliveryError::Conflict(_)));
        delivery
            .deliver(
                &source,
                &request(ArtifactConflictPolicy::Replace),
                8,
                &sha256,
            )
            .expect("replace target");
        assert_eq!(fs::read(target).expect("replaced bytes"), b"new-wave");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn replace_restores_the_previous_target_when_staging_commit_fails() {
        let root = root("replace-rollback");
        let destination = root.join("theme.wav");
        fs::write(&destination, b"old-wave").expect("old target");

        let error = replace_from_staging(&root.join("missing-staging"), &destination)
            .expect_err("missing staging must fail replacement");

        assert!(matches!(error, ArtifactDeliveryError::Io(_)));
        assert_eq!(
            fs::read(&destination).expect("restored target"),
            b"old-wave"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn unregistered_root_and_path_escape_are_rejected() {
        let root = root("invalid");
        let source = root.join("source.wav");
        fs::write(&source, b"wave").expect("source file");
        let sha256 = sha256_file(&source).expect("source hash");
        let delivery = FilesystemArtifactDelivery::single("controller", root.join("exports"))
            .expect("delivery adapter");
        let mut invalid = request(ArtifactConflictPolicy::Fail);
        invalid.relative_path = "../escape.wav".to_owned();
        assert!(matches!(
            delivery.deliver(&source, &invalid, 4, &sha256),
            Err(ArtifactDeliveryError::InvalidRequest(_))
        ));
        let mut unknown = request(ArtifactConflictPolicy::Fail);
        unknown.root_id = "unknown".to_owned();
        assert!(matches!(
            delivery.deliver(&source, &unknown, 4, &sha256),
            Err(ArtifactDeliveryError::UnknownRoot(root_id)) if root_id == "unknown"
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(windows)]
    #[test]
    fn existing_directory_link_cannot_redirect_creation_outside_the_registered_root() {
        let root = root("directory-link");
        let source = root.join("source.wav");
        fs::write(&source, b"wave").expect("source file");
        let sha256 = sha256_file(&source).expect("source hash");
        let export_root = root.join("exports");
        let delivery = FilesystemArtifactDelivery::single("controller", &export_root)
            .expect("delivery adapter");
        let outside = root.join("outside");
        fs::create_dir_all(&outside).expect("outside directory");
        let link = export_root.join("escape");
        if let Err(error) = symlink_dir(&outside, &link) {
            assert!(
                error.kind() == std::io::ErrorKind::PermissionDenied
                    || error.raw_os_error() == Some(1314),
                "unexpected directory-link error: {error}"
            );
            let _ = fs::remove_dir_all(root);
            return;
        }
        let request = ArtifactDeliveryRequest {
            root_id: "controller".to_owned(),
            relative_path: "escape/new/theme.wav".to_owned(),
            conflict_policy: ArtifactConflictPolicy::Fail,
        };

        assert!(matches!(
            delivery.deliver(&source, &request, 4, &sha256),
            Err(ArtifactDeliveryError::InvalidRequest(_))
        ));
        assert!(!outside.join("new").exists());

        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(root);
    }
}
