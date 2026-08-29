use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use sha2::{Digest, Sha256};
use timbre_application::{
    SystemInteractionAssetPersistenceError, SystemInteractionManagedAssetReaderPort,
    SystemInteractionManagedAssetWriterPort,
};

static SYSTEM_INTERACTION_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);
const MANAGED_PREFIX: &str = "generated/system-interaction/";

#[derive(Debug)]
pub struct FilesystemSystemInteractionAssetWriter {
    root: PathBuf,
}

impl FilesystemSystemInteractionAssetWriter {
    /// Creates a writer rooted at the trusted Timbre data directory.
    ///
    /// # Errors
    ///
    /// Returns an error unless the root is absolute, creatable, and canonicalizable.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, SystemInteractionAssetPersistenceError> {
        let root = root.into();
        if !root.is_absolute() {
            return Err(error(format!(
                "system interaction managed asset root must be absolute: {}",
                root.display()
            )));
        }
        fs::create_dir_all(&root).map_err(|source| {
            error(format!(
                "create system interaction managed asset root {}: {source}",
                root.display()
            ))
        })?;
        let root = fs::canonicalize(&root).map_err(|source| {
            error(format!(
                "canonicalize system interaction managed asset root {}: {source}",
                root.display()
            ))
        })?;
        if !root.is_dir() {
            return Err(error(format!(
                "system interaction managed asset root is not a directory: {}",
                root.display()
            )));
        }
        Ok(Self { root })
    }

    fn write_inner(
        &self,
        relative_path: &str,
        bytes: &[u8],
        expected_sha256: &str,
    ) -> Result<(), SystemInteractionAssetPersistenceError> {
        validate_request(relative_path, bytes, expected_sha256)?;
        let normalized = relative_path
            .split('/')
            .fold(PathBuf::new(), |path, segment| path.join(segment));
        let file_name = normalized
            .file_name()
            .ok_or_else(|| error("managed system interaction path has no filename"))?;
        let parent = prepare_parent(
            &self.root,
            normalized.parent().unwrap_or_else(|| Path::new("")),
        )?;
        let destination = parent.join(file_name);
        if destination.exists() {
            return verify_existing(&self.root, &destination, bytes, expected_sha256);
        }
        let sequence = SYSTEM_INTERACTION_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let staging =
            destination.with_extension(format!("wav.staging-{}-{sequence}", std::process::id()));
        let result = (|| {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&staging)
                .map_err(|source| {
                    error(format!(
                        "create system interaction staging file {}: {source}",
                        staging.display()
                    ))
                })?;
            file.write_all(bytes).map_err(|source| {
                error(format!(
                    "write system interaction staging file {}: {source}",
                    staging.display()
                ))
            })?;
            file.flush().map_err(|source| {
                error(format!(
                    "flush system interaction staging file {}: {source}",
                    staging.display()
                ))
            })?;
            file.sync_all().map_err(|source| {
                error(format!(
                    "sync system interaction staging file {}: {source}",
                    staging.display()
                ))
            })?;
            drop(file);
            verify_existing(&self.root, &staging, bytes, expected_sha256)?;
            match fs::hard_link(&staging, &destination) {
                Ok(()) => Ok(()),
                Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
                    verify_existing(&self.root, &destination, bytes, expected_sha256)
                }
                Err(source) => Err(error(format!(
                    "commit system interaction managed asset {}: {source}",
                    destination.display()
                ))),
            }
        })();
        let _ = fs::remove_file(&staging);
        result
    }
}

impl SystemInteractionManagedAssetWriterPort for FilesystemSystemInteractionAssetWriter {
    fn write_verified(
        &self,
        relative_path: &str,
        bytes: &[u8],
        expected_sha256: &str,
    ) -> Result<(), SystemInteractionAssetPersistenceError> {
        self.write_inner(relative_path, bytes, expected_sha256)
    }
}

impl SystemInteractionManagedAssetReaderPort for FilesystemSystemInteractionAssetWriter {
    fn read_verified(
        &self,
        relative_path: &str,
        expected_sha256: &str,
    ) -> Result<Vec<u8>, SystemInteractionAssetPersistenceError> {
        validate_relative_path(relative_path)?;
        if expected_sha256.len() != 64
            || !expected_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(error("managed system interaction read SHA-256 is invalid"));
        }
        let normalized = relative_path
            .split('/')
            .fold(PathBuf::new(), |path, segment| path.join(segment));
        let candidate = self.root.join(normalized);
        let canonical = fs::canonicalize(&candidate).map_err(|source| {
            error(format!(
                "canonicalize managed system interaction WAV {}: {source}",
                candidate.display()
            ))
        })?;
        if !canonical.starts_with(&self.root) || !canonical.is_file() {
            return Err(error(
                "managed system interaction WAV escapes its trusted data root",
            ));
        }
        let bytes = fs::read(&canonical).map_err(|source| {
            error(format!(
                "read managed system interaction WAV {}: {source}",
                canonical.display()
            ))
        })?;
        if bytes.is_empty() || sha256_hex(&bytes) != expected_sha256 {
            return Err(error(
                "managed system interaction WAV drifted from its expected SHA-256",
            ));
        }
        Ok(bytes)
    }
}

fn validate_request(
    relative_path: &str,
    bytes: &[u8],
    expected_sha256: &str,
) -> Result<(), SystemInteractionAssetPersistenceError> {
    validate_relative_path(relative_path)?;
    if bytes.is_empty() {
        return Err(error("managed system interaction WAV must not be empty"));
    }
    if expected_sha256.len() != 64
        || !expected_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        || sha256_hex(bytes) != expected_sha256
    {
        return Err(error(
            "managed system interaction WAV SHA-256 does not match expected media identity",
        ));
    }
    Ok(())
}

fn validate_relative_path(
    relative_path: &str,
) -> Result<(), SystemInteractionAssetPersistenceError> {
    if !relative_path.starts_with(MANAGED_PREFIX)
        || !relative_path.ends_with(".wav")
        || relative_path.len() > 512
        || relative_path.contains('\\')
        || relative_path
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
        || !relative_path.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'/' | b'.' | b'_' | b'-')
        })
    {
        return Err(error(
            "managed system interaction path must be a safe generated/system-interaction/*.wav path",
        ));
    }
    Ok(())
}

fn prepare_parent(
    root: &Path,
    relative_parent: &Path,
) -> Result<PathBuf, SystemInteractionAssetPersistenceError> {
    let mut parent = root.to_owned();
    for component in relative_parent.components() {
        let candidate = parent.join(component.as_os_str());
        match fs::create_dir(&candidate) {
            Ok(()) => {}
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => {
                return Err(error(format!(
                    "create managed system interaction directory {}: {source}",
                    candidate.display()
                )));
            }
        }
        let canonical = fs::canonicalize(&candidate).map_err(|source| {
            error(format!(
                "canonicalize managed system interaction directory {}: {source}",
                candidate.display()
            ))
        })?;
        if !canonical.starts_with(root) || !canonical.is_dir() {
            return Err(error(
                "managed system interaction directory escapes its trusted data root",
            ));
        }
        parent = canonical;
    }
    Ok(parent)
}

fn verify_existing(
    root: &Path,
    path: &Path,
    expected_bytes: &[u8],
    expected_sha256: &str,
) -> Result<(), SystemInteractionAssetPersistenceError> {
    let canonical = fs::canonicalize(path).map_err(|source| {
        error(format!(
            "canonicalize managed system interaction WAV {}: {source}",
            path.display()
        ))
    })?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return Err(error(
            "managed system interaction WAV escapes its trusted data root",
        ));
    }
    let actual = fs::read(&canonical).map_err(|source| {
        error(format!(
            "read managed system interaction WAV {}: {source}",
            canonical.display()
        ))
    })?;
    if actual != expected_bytes || sha256_hex(&actual) != expected_sha256 {
        return Err(error(format!(
            "managed system interaction WAV conflicts with existing file {}",
            canonical.display()
        )));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn error(message: impl Into<String>) -> SystemInteractionAssetPersistenceError {
    SystemInteractionAssetPersistenceError::new(message)
}

#[cfg(test)]
mod tests {
    use std::{fs, time::SystemTime};

    use sha2::{Digest, Sha256};
    use timbre_application::{
        SystemInteractionManagedAssetReaderPort, SystemInteractionManagedAssetWriterPort,
    };

    use super::FilesystemSystemInteractionAssetWriter;

    fn temporary_root() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "timbre-system-interaction-assets-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ))
    }

    fn hash(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn managed_writer_is_atomic_idempotent_and_rejects_conflicts() {
        let root = temporary_root();
        let writer = FilesystemSystemInteractionAssetWriter::new(&root).expect("writer");
        let relative = "generated/system-interaction/confirm--neutral_clear--balanced--fixture.wav";
        let bytes = b"verified wav fixture";
        writer
            .write_verified(relative, bytes, &hash(bytes))
            .expect("first write");
        writer
            .write_verified(relative, bytes, &hash(bytes))
            .expect("idempotent write");
        assert_eq!(fs::read(root.join(relative)).expect("stored bytes"), bytes);
        assert!(
            writer
                .write_verified(relative, b"different", &hash(b"different"))
                .is_err()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn managed_writer_rejects_paths_and_hashes_outside_the_closed_contract() {
        let root = temporary_root();
        let writer = FilesystemSystemInteractionAssetWriter::new(&root).expect("writer");
        for relative in [
            "generated/system-interaction/../escape.wav",
            "generated/other/escape.wav",
            "/absolute.wav",
            "generated/system-interaction/not-wave.bin",
        ] {
            assert!(
                writer
                    .write_verified(relative, b"wav", &hash(b"wav"))
                    .is_err()
            );
        }
        assert!(
            writer
                .write_verified(
                    "generated/system-interaction/hash.wav",
                    b"wav",
                    &"0".repeat(64),
                )
                .is_err()
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn managed_reader_revalidates_path_and_hash_and_rejects_file_drift() {
        let root = temporary_root();
        let writer = FilesystemSystemInteractionAssetWriter::new(&root).expect("writer");
        let relative = "generated/system-interaction/reviewed/verified.wav";
        let bytes = b"verified reviewed wav fixture";
        let expected = hash(bytes);
        writer
            .write_verified(relative, bytes, &expected)
            .expect("write fixture");
        assert_eq!(
            writer
                .read_verified(relative, &expected)
                .expect("verified read"),
            bytes
        );
        assert!(writer.read_verified(relative, &"0".repeat(64)).is_err());
        assert!(
            writer
                .read_verified("generated/system-interaction/../escape.wav", &expected)
                .is_err()
        );

        fs::write(root.join(relative), b"drifted reviewed wav").expect("tamper fixture");
        assert!(writer.read_verified(relative, &expected).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
