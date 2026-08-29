use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use timbre_application::{
    ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError, ProjectDocumentStorePort,
    ValidatedProjectDocument,
};
use timbre_domain::{ProjectDocument, ProjectId, ProjectRevision};

static STORE_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// JSON repository for the single authoritative Timbre project document.
#[derive(Debug)]
pub struct ProjectDocumentStore {
    path: PathBuf,
}

impl ProjectDocumentStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn load_document(&self) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
        let transaction = self.acquire_transaction_lock()?;
        self.load_document_locked(transaction.document_path())
    }

    /// Caller holds the stable OS-backed transaction lock throughout recovery and read.
    fn load_document_locked(
        &self,
        document_path: &Path,
    ) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
        self.recover_interrupted_replace(document_path)?;
        if !path_exists(document_path)? {
            let document = empty_document()?;
            let bytes = serialize_document(&document)?;
            self.write_document_bytes_locked(document_path, &bytes)?;
            return self.read_document_locked(document_path);
        }
        self.read_document_locked(document_path)
    }

    fn read_document_locked(
        &self,
        document_path: &Path,
    ) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
        validate_regular_file(document_path, "project document")?;
        let bytes =
            fs::read(document_path).map_err(|error| storage_error("read", document_path, error))?;
        let document: ProjectDocument = serde_json::from_slice(&bytes).map_err(|error| {
            ProjectDocumentStoreError::new(format!(
                "parse project document {}: {error}",
                document_path.display()
            ))
        })?;
        ValidatedProjectDocument::new(document).map_err(|error| {
            ProjectDocumentStoreError::new(format!(
                "validate project document {}: {error}",
                document_path.display()
            ))
        })
    }

    /// Caller holds the stable OS-backed transaction lock; this never reads or compares a
    /// document itself.
    fn write_document_bytes_locked(
        &self,
        document_path: &Path,
        bytes: &[u8],
    ) -> Result<(), ProjectDocumentStoreError> {
        let parent = document_path.parent().ok_or_else(|| {
            ProjectDocumentStoreError::new(format!(
                "project document path has no parent: {}",
                document_path.display()
            ))
        })?;

        let temp_path = self.temp_path(document_path);
        let write_result = (|| -> Result<(), ProjectDocumentStoreError> {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp_path)
                .map_err(|error| storage_error("create temporary document", &temp_path, error))?;
            file.write_all(&bytes)
                .map_err(|error| storage_error("write temporary document", &temp_path, error))?;
            file.sync_all()
                .map_err(|error| storage_error("sync temporary document", &temp_path, error))?;
            drop(file);
            self.replace_from_temp(document_path, &temp_path)?;
            sync_parent_directory(parent)?;
            Ok(())
        })();
        if write_result.is_err() {
            let _ = fs::remove_file(&temp_path);
        }
        write_result
    }

    fn replace_from_temp(
        &self,
        document_path: &Path,
        temp_path: &Path,
    ) -> Result<(), ProjectDocumentStoreError> {
        validate_regular_file(temp_path, "temporary project document")?;
        if !path_exists(document_path)? {
            return fs::rename(temp_path, document_path)
                .map_err(|error| storage_error("commit project document", document_path, error));
        }
        validate_regular_file(document_path, "project document")?;

        let backup_path = self.backup_path(document_path);
        if path_exists(&backup_path)? {
            validate_regular_file(&backup_path, "project document backup")?;
            fs::remove_file(&backup_path)
                .map_err(|error| storage_error("remove stale backup", &backup_path, error))?;
        }
        fs::rename(document_path, &backup_path)
            .map_err(|error| storage_error("stage previous document", document_path, error))?;
        if let Err(error) = fs::rename(temp_path, document_path) {
            let restore_error = fs::rename(&backup_path, document_path).err();
            return Err(ProjectDocumentStoreError::new(match restore_error {
                Some(restore_error) => format!(
                    "commit project document {}: {error}; restore previous document: {restore_error}",
                    document_path.display()
                ),
                None => format!(
                    "commit project document {}: {error}",
                    document_path.display()
                ),
            }));
        }
        fs::remove_file(&backup_path)
            .map_err(|error| storage_error("remove document backup", &backup_path, error))?;
        Ok(())
    }

    fn recover_interrupted_replace(
        &self,
        document_path: &Path,
    ) -> Result<(), ProjectDocumentStoreError> {
        let backup_path = self.backup_path(document_path);
        let document_exists = path_exists(document_path)?;
        let backup_exists = path_exists(&backup_path)?;
        if backup_exists {
            validate_regular_file(&backup_path, "project document backup")?;
        }
        if !document_exists && backup_exists {
            fs::rename(&backup_path, document_path)
                .map_err(|error| storage_error("recover project document", document_path, error))?;
        } else if document_exists && backup_exists {
            validate_regular_file(document_path, "project document")?;
            // Never discard the rollback candidate left by a crash until the promoted bytes pass
            // the complete domain and reserved-extension validators.
            self.read_document_locked(document_path)?;
            fs::remove_file(&backup_path)
                .map_err(|error| storage_error("clean recovered backup", &backup_path, error))?;
        }
        self.cleanup_stale_temp_files(document_path)?;
        sync_parent_directory(document_path.parent().ok_or_else(|| {
            ProjectDocumentStoreError::new("project document path has no parent")
        })?)?;
        Ok(())
    }

    fn cleanup_stale_temp_files(
        &self,
        document_path: &Path,
    ) -> Result<(), ProjectDocumentStoreError> {
        let parent = document_path
            .parent()
            .ok_or_else(|| ProjectDocumentStoreError::new("project document path has no parent"))?;
        let file_name = document_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| {
                ProjectDocumentStoreError::new("project document filename is invalid")
            })?;
        let prefix = format!("{file_name}.tmp-");
        for entry in fs::read_dir(parent)
            .map_err(|error| storage_error("scan project directory", parent, error))?
        {
            let entry = entry
                .map_err(|error| storage_error("read project directory entry", parent, error))?;
            let name = entry.file_name();
            if !name
                .to_str()
                .is_some_and(|candidate| candidate.starts_with(&prefix))
            {
                continue;
            }
            let stale_path = entry.path();
            validate_regular_file(&stale_path, "stale temporary project document")?;
            fs::remove_file(&stale_path).map_err(|error| {
                storage_error("clean stale temporary document", &stale_path, error)
            })?;
        }
        Ok(())
    }

    fn backup_path(&self, document_path: &Path) -> PathBuf {
        document_path.with_extension("json.backup")
    }

    fn temp_path(&self, document_path: &Path) -> PathBuf {
        let sequence = STORE_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        document_path.with_extension(format!("json.tmp-{}-{sequence}", std::process::id()))
    }

    fn acquire_transaction_lock(
        &self,
    ) -> Result<ProjectDocumentTransactionLock, ProjectDocumentStoreError> {
        let document_path = resolve_managed_document_path(&self.path)?;
        let lock_path = document_path.with_extension("json.lock");
        validate_optional_regular_file(&lock_path, "project document lock")?;
        let file = open_transaction_lock_file(&lock_path, true)
            .map_err(|error| storage_error("open project document lock", &lock_path, error))?;
        let metadata = file
            .metadata()
            .map_err(|error| storage_error("inspect project document lock", &lock_path, error))?;
        validate_regular_metadata(&metadata, &lock_path, "project document lock")?;
        #[cfg(test)]
        signal_test_lock_opened()?;
        file.lock()
            .map_err(|error| storage_error("lock project document", &lock_path, error))?;
        let transaction = ProjectDocumentTransactionLock {
            file,
            document_path,
        };
        // Revalidate after acquisition so a replaced path or reparse point cannot silently move
        // the document transaction away from the canonical lock identity.
        validate_directory_chain(
            transaction
                .document_path()
                .parent()
                .ok_or_else(|| ProjectDocumentStoreError::new("project document has no parent"))?,
        )?;
        validate_optional_regular_file(transaction.document_path(), "project document")?;
        validate_regular_file(&lock_path, "project document lock")?;
        validate_transaction_lock_path_identity(&transaction.file, &lock_path)?;
        Ok(transaction)
    }
}

impl ProjectDocumentStorePort for ProjectDocumentStore {
    fn load(&self) -> Result<ValidatedProjectDocument, ProjectDocumentStoreError> {
        self.load_document()
    }

    fn compare_and_swap(
        &self,
        expected_revision: ProjectRevision,
        document: &ValidatedProjectDocument,
    ) -> Result<ProjectDocumentStoreCasOutcome, ProjectDocumentStoreError> {
        if document.revision() <= expected_revision {
            return Err(ProjectDocumentStoreError::new(
                "compare-and-swap document revision must advance expected revision",
            ));
        }
        let transaction = self.acquire_transaction_lock()?;
        let document_path = transaction.document_path();
        let current = self.load_document_locked(document_path)?;
        if current.revision() != expected_revision {
            return Ok(ProjectDocumentStoreCasOutcome::Conflict { current });
        }
        #[cfg(test)]
        wait_at_test_cas_prewrite()?;
        let bytes = serialize_document(document.document())?;
        self.write_document_bytes_locked(document_path, &bytes)?;
        let committed = self.read_document_locked(document_path)?;
        if committed != *document {
            return Err(ProjectDocumentStoreError::new(
                "committed project document does not match the compare-and-swap proposal",
            ));
        }
        Ok(ProjectDocumentStoreCasOutcome::Applied {
            document: committed,
        })
    }
}

#[cfg(test)]
fn signal_test_lock_opened() -> Result<(), ProjectDocumentStoreError> {
    let Some(path) = std::env::var_os("TIMBRE_PROJECT_STORE_TEST_LOCK_OPENED") else {
        return Ok(());
    };
    let path = PathBuf::from(path);
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(|error| storage_error("create lock-open test marker", &path, error))?;
    file.write_all(b"opened")
        .map_err(|error| storage_error("write lock-open test marker", &path, error))?;
    file.sync_all()
        .map_err(|error| storage_error("sync lock-open test marker", &path, error))
}

#[cfg(test)]
fn wait_at_test_cas_prewrite() -> Result<(), ProjectDocumentStoreError> {
    let Some(ready_path) = std::env::var_os("TIMBRE_PROJECT_STORE_TEST_PREWRITE_READY") else {
        return Ok(());
    };
    let gate_path = std::env::var_os("TIMBRE_PROJECT_STORE_TEST_PREWRITE_GATE")
        .map(PathBuf::from)
        .ok_or_else(|| ProjectDocumentStoreError::new("missing CAS prewrite test gate"))?;
    let ready_path = PathBuf::from(ready_path);
    let mut ready = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&ready_path)
        .map_err(|error| storage_error("create CAS prewrite test marker", &ready_path, error))?;
    ready
        .write_all(b"ready")
        .map_err(|error| storage_error("write CAS prewrite test marker", &ready_path, error))?;
    ready
        .sync_all()
        .map_err(|error| storage_error("sync CAS prewrite test marker", &ready_path, error))?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !gate_path.exists() {
        if std::time::Instant::now() >= deadline {
            return Err(ProjectDocumentStoreError::new(format!(
                "timed out waiting for CAS prewrite test gate {}",
                gate_path.display()
            )));
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    Ok(())
}

#[derive(Debug)]
struct ProjectDocumentTransactionLock {
    file: File,
    document_path: PathBuf,
}

impl ProjectDocumentTransactionLock {
    fn document_path(&self) -> &Path {
        &self.document_path
    }
}

impl Drop for ProjectDocumentTransactionLock {
    fn drop(&mut self) {
        let _ = File::unlock(&self.file);
    }
}

fn open_transaction_lock_file(path: &Path, create: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(create);
    configure_transaction_lock_sharing(&mut options);
    options.open(path)
}

#[cfg(windows)]
fn configure_transaction_lock_sharing(options: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;

    // Legal contenders must be able to open the same coordination file and queue in
    // `File::lock()`. Deliberately omitting FILE_SHARE_DELETE keeps the name bound to this file
    // object until every transaction/waiter handle has closed.
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
}

#[cfg(not(windows))]
fn configure_transaction_lock_sharing(_options: &mut OpenOptions) {}

#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WindowsFileIdentity {
    volume_serial_number: u64,
    file_index: u64,
}

#[cfg(windows)]
fn windows_file_identity(
    file: &File,
    path: &Path,
) -> Result<WindowsFileIdentity, ProjectDocumentStoreError> {
    let cloned = file
        .try_clone()
        .map_err(|error| storage_error("clone project document lock handle", path, error))?;
    let handle = winapi_util::Handle::from_file(cloned);
    let information = winapi_util::file::information(&handle)
        .map_err(|error| storage_error("read project document lock identity", path, error))?;
    Ok(WindowsFileIdentity {
        volume_serial_number: information.volume_serial_number(),
        file_index: information.file_index(),
    })
}

#[cfg(windows)]
fn validate_transaction_lock_path_identity(
    locked_file: &File,
    lock_path: &Path,
) -> Result<(), ProjectDocumentStoreError> {
    let locked_identity = windows_file_identity(locked_file, lock_path)?;
    let path_file = open_transaction_lock_file(lock_path, false)
        .map_err(|error| storage_error("reopen project document lock", lock_path, error))?;
    let path_metadata = path_file.metadata().map_err(|error| {
        storage_error("inspect reopened project document lock", lock_path, error)
    })?;
    validate_regular_metadata(&path_metadata, lock_path, "project document lock")?;
    let path_identity = windows_file_identity(&path_file, lock_path)?;
    if locked_identity != path_identity {
        return Err(ProjectDocumentStoreError::new(format!(
            "project document lock path no longer identifies the locked file: {}",
            lock_path.display()
        )));
    }
    Ok(())
}

#[cfg(not(windows))]
fn validate_transaction_lock_path_identity(
    _locked_file: &File,
    lock_path: &Path,
) -> Result<(), ProjectDocumentStoreError> {
    validate_regular_file(lock_path, "project document lock")
}

fn resolve_managed_document_path(path: &Path) -> Result<PathBuf, ProjectDocumentStoreError> {
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(ProjectDocumentStoreError::new(
            "project document path must not contain parent traversal",
        ));
    }
    let file_name = path
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| ProjectDocumentStoreError::new("project document path has no filename"))?;
    if file_name.to_str().is_none() {
        return Err(ProjectDocumentStoreError::new(
            "project document filename must be valid Unicode",
        ));
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| {
            ProjectDocumentStoreError::new(format!(
                "project document path has no managed parent: {}",
                path.display()
            ))
        })?;
    validate_existing_directory_chain(parent)?;
    fs::create_dir_all(parent)
        .map_err(|error| storage_error("create project directory", parent, error))?;
    validate_directory_chain(parent)?;
    let canonical_parent = fs::canonicalize(parent)
        .map_err(|error| storage_error("canonicalize project directory", parent, error))?;
    validate_directory_chain(&canonical_parent)?;
    let document_path = canonical_parent.join(file_name);
    validate_optional_regular_file(&document_path, "project document")?;
    Ok(document_path)
}

fn validate_existing_directory_chain(path: &Path) -> Result<(), ProjectDocumentStoreError> {
    let mut current = PathBuf::new();
    let mut reached_missing_component = false;
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(ProjectDocumentStoreError::new(
                "managed project directory must not contain parent traversal",
            ));
        }
        current.push(component.as_os_str());
        if matches!(
            component,
            Component::Prefix(_) | Component::RootDir | Component::CurDir
        ) {
            continue;
        }
        if reached_missing_component {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) => validate_directory_metadata(
                &metadata,
                &current,
                "managed project directory component",
            )?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                reached_missing_component = true;
            }
            Err(error) => {
                return Err(storage_error(
                    "inspect managed project directory component",
                    &current,
                    error,
                ));
            }
        }
    }
    Ok(())
}

fn validate_directory_chain(path: &Path) -> Result<(), ProjectDocumentStoreError> {
    let mut current = PathBuf::new();
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(ProjectDocumentStoreError::new(
                "managed project directory must not contain parent traversal",
            ));
        }
        current.push(component.as_os_str());
        if matches!(
            component,
            Component::Prefix(_) | Component::RootDir | Component::CurDir
        ) {
            continue;
        }
        let metadata = fs::symlink_metadata(&current).map_err(|error| {
            storage_error(
                "inspect managed project directory component",
                &current,
                error,
            )
        })?;
        validate_directory_metadata(&metadata, &current, "managed project directory component")?;
    }
    Ok(())
}

fn validate_directory_metadata(
    metadata: &Metadata,
    path: &Path,
    description: &str,
) -> Result<(), ProjectDocumentStoreError> {
    if metadata_is_link_or_reparse(metadata) || !metadata.is_dir() {
        return Err(ProjectDocumentStoreError::new(format!(
            "{description} must be a real directory, not a link, reparse point, or special file: {}",
            path.display()
        )));
    }
    Ok(())
}

fn validate_optional_regular_file(
    path: &Path,
    description: &str,
) -> Result<(), ProjectDocumentStoreError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => validate_regular_metadata(&metadata, path, description),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(storage_error("inspect", path, error)),
    }
}

fn validate_regular_file(path: &Path, description: &str) -> Result<(), ProjectDocumentStoreError> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| storage_error("inspect", path, error))?;
    validate_regular_metadata(&metadata, path, description)
}

fn validate_regular_metadata(
    metadata: &Metadata,
    path: &Path,
    description: &str,
) -> Result<(), ProjectDocumentStoreError> {
    if metadata_is_link_or_reparse(metadata) || !metadata.is_file() {
        return Err(ProjectDocumentStoreError::new(format!(
            "{description} must be a stable regular file, not a link, reparse point, or special file: {}",
            path.display()
        )));
    }
    Ok(())
}

fn path_exists(path: &Path) -> Result<bool, ProjectDocumentStoreError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(storage_error("inspect", path, error)),
    }
}

#[cfg(windows)]
fn metadata_is_link_or_reparse(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn metadata_is_link_or_reparse(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink()
}

/// Resolves the canonical project document below the desktop local-data root.
#[must_use]
pub fn project_document_path(data_directory: impl AsRef<Path>) -> PathBuf {
    data_directory
        .as_ref()
        .join("project")
        .join("project-document.json")
}

fn serialize_document(document: &ProjectDocument) -> Result<Vec<u8>, ProjectDocumentStoreError> {
    document.validate().map_err(|error| {
        ProjectDocumentStoreError::new(format!("validate project document before save: {error}"))
    })?;
    let mut bytes = serde_json::to_vec_pretty(document).map_err(|error| {
        ProjectDocumentStoreError::new(format!("serialize project document: {error}"))
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn empty_document() -> Result<ProjectDocument, ProjectDocumentStoreError> {
    ProjectDocument::empty(
        ProjectId::parse(generate_uuid("project")).map_err(|error| {
            ProjectDocumentStoreError::new(format!("generate project id: {error}"))
        })?,
        "Untitled Project",
        current_timestamp(),
    )
    .map_err(|error| ProjectDocumentStoreError::new(format!("create empty project: {error}")))
}

fn generate_uuid(namespace: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = u128::from(STORE_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed));
    let mut hash = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58du128;
    for byte in namespace
        .bytes()
        .chain(now.to_le_bytes())
        .chain(sequence.to_le_bytes())
    {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013bu128);
    }
    let mut bytes = hash.to_be_bytes();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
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

fn storage_error(action: &str, path: &Path, error: io::Error) -> ProjectDocumentStoreError {
    ProjectDocumentStoreError::new(format!("{action} {}: {error}", path.display()))
}

#[cfg(unix)]
fn sync_parent_directory(parent: &Path) -> Result<(), ProjectDocumentStoreError> {
    File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| storage_error("sync project directory", parent, error))
}

#[cfg(not(unix))]
fn sync_parent_directory(_parent: &Path) -> Result<(), ProjectDocumentStoreError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::{
            Arc, Barrier,
            atomic::{AtomicU64, Ordering},
        },
    };
    #[cfg(windows)]
    use std::{
        fs::{File, OpenOptions},
        io::Write,
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };

    use serde_json::json;
    use timbre_application::{
        ProjectDocumentStoreCasOutcome, ProjectDocumentStorePort, ValidatedProjectDocument,
    };
    use timbre_domain::ExtensionValue;
    #[cfg(windows)]
    use timbre_domain::ProjectRevision;

    use super::{ProjectDocumentStore, project_document_path};

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);
    #[cfg(windows)]
    const LOCK_REPLACEMENT_CHILD_MODE: &str = "TIMBRE_PROJECT_STORE_LOCK_REPLACEMENT_CHILD_MODE";

    fn test_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "timbre-project-store-{name}-{}-{}",
            std::process::id(),
            TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn missing_document_initializes_an_empty_schema_v1_document() {
        let directory = test_directory("missing");
        let store = ProjectDocumentStore::new(project_document_path(&directory));
        let document = store.load().expect("load missing document");

        assert_eq!(document.revision().get(), 0);
        assert!(document.assets().is_empty());
        assert!(document.extensions().is_empty());
        assert!(store.path().exists());
        let persisted: serde_json::Value =
            serde_json::from_slice(&fs::read(store.path()).expect("empty document bytes"))
                .expect("empty document JSON");
        assert_eq!(persisted["schema_version"], "1.0.0");
        assert_eq!(persisted["audio_settings"]["sample_rate_hz"], 48_000);
        assert_eq!(persisted["audio_settings"]["timeline_unit"], "sample_frame");
        assert_eq!(persisted["characters"], json!({}));
        assert_eq!(persisted["character_voice_assignments"], json!([]));
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn cas_save_and_load_round_trip_preserves_the_document() {
        let directory = test_directory("roundtrip");
        let store = ProjectDocumentStore::new(directory.join("project-document.json"));
        let original = store.load().expect("empty document");
        let mut document = original.document().clone();
        document
            .set_extension(
                "timbre.generation",
                serde_json::from_value::<ExtensionValue>(json!({"jobs": {}}))
                    .expect("extension value"),
                "2026-08-02T12:00:00Z",
            )
            .expect("extension");

        let document = ValidatedProjectDocument::new(document).expect("validated document");
        assert!(matches!(
            store
                .compare_and_swap(original.revision(), &document)
                .expect("save document"),
            ProjectDocumentStoreCasOutcome::Applied { .. }
        ));
        let loaded = store.load().expect("load document");
        assert_eq!(loaded, document);
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn replacement_keeps_complete_json_and_cleans_staging_files() {
        let directory = test_directory("atomic");
        let store = ProjectDocumentStore::new(directory.join("project-document.json"));
        let original = store.load().expect("empty document");
        let mut document = original.document().clone();
        document
            .set_extension(
                "timbre.generation",
                serde_json::from_value::<ExtensionValue>(json!({"jobs": {}}))
                    .expect("extension value"),
                "2026-08-02T12:00:01Z",
            )
            .expect("extension");
        let document = ValidatedProjectDocument::new(document).expect("validated replacement");
        assert!(matches!(
            store
                .compare_and_swap(original.revision(), &document)
                .expect("atomic replace"),
            ProjectDocumentStoreCasOutcome::Applied { .. }
        ));

        let bytes = fs::read(store.path()).expect("read committed document");
        let parsed: serde_json::Value = serde_json::from_slice(&bytes).expect("complete JSON");
        assert_eq!(parsed["revision"], 1);
        let mut files: Vec<_> = fs::read_dir(&directory)
            .expect("read project directory")
            .map(|entry| entry.expect("directory entry").file_name())
            .collect();
        files.sort();
        assert_eq!(
            files,
            ["project-document.json", "project-document.json.lock"],
            "the stable OS lock file is intentionally retained"
        );
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn load_rejects_manually_polluted_known_arrangement_extension_before_any_use_case() {
        let directory = test_directory("known-extension-pollution");
        let store = ProjectDocumentStore::new(directory.join("project-document.json"));
        let mut raw = store.load().expect("initialize document").into_document();
        raw.set_extension(
            "timbre.music-arrangement",
            serde_json::from_value::<ExtensionValue>(
                json!({"schema_version":"1.0.0","records":"not-an-object"}),
            )
            .expect("raw extension JSON"),
            "2026-08-10T00:00:00Z",
        )
        .expect("raw document mutation for manual-pollution simulation");
        fs::write(
            store.path(),
            serde_json::to_vec_pretty(&raw).expect("manual document JSON"),
        )
        .expect("write manual pollution");

        let error = store
            .load()
            .expect_err("known malformed arrangement extension must fail during load");
        assert!(error.to_string().contains("known project extension"));
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn recovery_never_discards_a_valid_backup_before_promoted_bytes_validate() {
        let directory = test_directory("invalid-promoted-backup");
        let path = directory.join("project-document.json");
        let store = ProjectDocumentStore::new(&path);
        let original = store.load().expect("initialize recovery document");
        let original_bytes = fs::read(&path).expect("original recovery bytes");
        let backup = path.with_extension("json.backup");
        fs::rename(&path, &backup).expect("stage valid recovery backup");
        fs::write(&path, b"{\"schema_version\":\"broken\"}")
            .expect("write invalid promoted document");

        assert!(
            ProjectDocumentStore::new(&path).load().is_err(),
            "invalid promoted bytes fail closed"
        );
        assert_eq!(
            fs::read(&backup).expect("valid backup retained"),
            original_bytes
        );

        fs::remove_file(&path).expect("remove invalid promoted document");
        let recovered = ProjectDocumentStore::new(&path)
            .load()
            .expect("recover retained backup");
        assert_eq!(recovered, original);
        assert!(!backup.exists());
        drop(store);
        fs::remove_dir_all(directory).expect("remove backup validation directory");
    }

    #[test]
    fn compare_and_swap_rejects_stale_writer_and_preserves_both_extensions_after_restart() {
        let directory = test_directory("cas-stale-extension");
        let path = directory.join("project-document.json");
        let store = ProjectDocumentStore::new(path.clone());
        let original = store.load().expect("empty document");

        let mut generation_update = original.document().clone();
        generation_update
            .set_extension(
                "timbre.generation",
                serde_json::from_value::<ExtensionValue>(json!({"jobs":{}}))
                    .expect("generation extension"),
                "2026-08-10T00:00:00Z",
            )
            .expect("generation update");
        let generation_update =
            ValidatedProjectDocument::new(generation_update).expect("validated generation update");
        assert!(matches!(
            store
                .compare_and_swap(original.revision(), &generation_update)
                .expect("generation compare-and-swap"),
            ProjectDocumentStoreCasOutcome::Applied { .. }
        ));

        let mut stale_arrangement_update = original.document().clone();
        stale_arrangement_update
            .set_extension(
                "timbre.music-arrangement",
                serde_json::from_value::<ExtensionValue>(
                    json!({"schema_version":"1.0.0","records":{}}),
                )
                .expect("arrangement extension"),
                "2026-08-10T00:00:01Z",
            )
            .expect("arrangement update");
        let stale_arrangement_update = ValidatedProjectDocument::new(stale_arrangement_update)
            .expect("validated stale arrangement update");
        let current = match store
            .compare_and_swap(original.revision(), &stale_arrangement_update)
            .expect("stale compare-and-swap")
        {
            ProjectDocumentStoreCasOutcome::Conflict { current } => current,
            ProjectDocumentStoreCasOutcome::Applied { .. } => {
                panic!("stale writer must not be allowed to overwrite generation extension")
            }
        };
        assert!(current.extensions().contains_key("timbre.generation"));

        let mut merged = current.document().clone();
        merged
            .set_extension(
                "timbre.music-arrangement",
                serde_json::from_value::<ExtensionValue>(
                    json!({"schema_version":"1.0.0","records":{}}),
                )
                .expect("arrangement extension"),
                "2026-08-10T00:00:02Z",
            )
            .expect("merged arrangement update");
        let merged = ValidatedProjectDocument::new(merged).expect("validated merged document");
        assert!(matches!(
            store
                .compare_and_swap(current.revision(), &merged)
                .expect("merged compare-and-swap"),
            ProjectDocumentStoreCasOutcome::Applied { .. }
        ));

        let restarted = ProjectDocumentStore::new(path);
        let loaded = restarted.load().expect("restart recovery load");
        assert!(loaded.extensions().contains_key("timbre.generation"));
        assert!(loaded.extensions().contains_key("timbre.music-arrangement"));
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn independent_store_instances_serialize_every_cas_and_preserve_a_conflict_merge() {
        for round in 0..500_u64 {
            let directory = test_directory(&format!("cross-instance-cas-{round}"));
            let path = directory.join("project-document.json");
            let initializer = ProjectDocumentStore::new(&path);
            let original = initializer.load().expect("initialize document");

            let proposals = ["test.cas-left", "test.cas-right"].map(|extension_key| {
                let mut proposal = original.document().clone();
                proposal
                    .set_extension(
                        extension_key,
                        serde_json::from_value::<ExtensionValue>(json!({"round": round}))
                            .expect("test extension"),
                        "2026-08-10T00:00:00Z",
                    )
                    .expect("proposal extension");
                ValidatedProjectDocument::new(proposal).expect("validated proposal")
            });
            let stores = [
                Arc::new(ProjectDocumentStore::new(&path)),
                Arc::new(ProjectDocumentStore::new(&path)),
            ];
            let expected_revision = original.revision();
            let barrier = Arc::new(Barrier::new(3));
            let outcomes = std::thread::scope(|scope| {
                let handles: Vec<_> = stores
                    .iter()
                    .zip(proposals.iter())
                    .map(|(store, proposal)| {
                        let store = store.clone();
                        let barrier = barrier.clone();
                        scope.spawn(move || {
                            barrier.wait();
                            store.compare_and_swap(expected_revision, proposal)
                        })
                    })
                    .collect();
                barrier.wait();
                handles
                    .into_iter()
                    .map(|handle| handle.join().expect("CAS thread"))
                    .collect::<Vec<_>>()
            });

            let mut applied = 0;
            let mut conflict = None;
            for outcome in outcomes {
                match outcome.expect("cross-instance CAS must not produce a storage error") {
                    ProjectDocumentStoreCasOutcome::Applied { .. } => applied += 1,
                    ProjectDocumentStoreCasOutcome::Conflict { current } => {
                        assert!(conflict.replace(current).is_none(), "only one conflict");
                    }
                }
            }
            assert_eq!(applied, 1, "round {round} must have exactly one winner");
            let current = conflict.expect("round must have exactly one conflict");
            let missing_key = if current.extensions().contains_key("test.cas-left") {
                "test.cas-right"
            } else {
                "test.cas-left"
            };
            let mut merged = current.document().clone();
            merged
                .set_extension(
                    missing_key,
                    serde_json::from_value::<ExtensionValue>(json!({"round": round}))
                        .expect("merged test extension"),
                    "2026-08-10T00:00:01Z",
                )
                .expect("merge losing proposal");
            let merged = ValidatedProjectDocument::new(merged).expect("validated merge");
            assert!(matches!(
                stores[0]
                    .compare_and_swap(current.revision(), &merged)
                    .expect("conflict merge retry"),
                ProjectDocumentStoreCasOutcome::Applied { .. }
            ));
            let restarted = ProjectDocumentStore::new(&path);
            let loaded = restarted.load().expect("restart after conflict merge");
            assert!(loaded.extensions().contains_key("test.cas-left"));
            assert!(loaded.extensions().contains_key("test.cas-right"));
            drop(restarted);
            drop(stores);
            drop(initializer);
            fs::remove_dir_all(directory).expect("remove test directory");
        }
    }

    #[test]
    fn canonical_dot_aliases_share_one_os_lock_identity() {
        let directory = test_directory("canonical-alias");
        let direct_path = directory.join("project-document.json");
        let dotted_path = directory.join(".").join("project-document.json");
        let initializer = ProjectDocumentStore::new(&direct_path);
        let original = initializer.load().expect("initialize alias document");
        let proposals = ["test.aliasleft", "test.aliasright"].map(|key| {
            let mut proposal = original.document().clone();
            proposal
                .set_extension(
                    key,
                    serde_json::from_value::<ExtensionValue>(json!({"alias": key}))
                        .expect("alias extension"),
                    "2026-08-10T00:00:00Z",
                )
                .expect("alias proposal");
            ValidatedProjectDocument::new(proposal).expect("validated alias proposal")
        });
        let stores = [
            Arc::new(ProjectDocumentStore::new(&direct_path)),
            Arc::new(ProjectDocumentStore::new(&dotted_path)),
        ];
        let expected_revision = original.revision();
        let barrier = Arc::new(Barrier::new(3));
        let outcomes = std::thread::scope(|scope| {
            let handles: Vec<_> = stores
                .iter()
                .zip(proposals.iter())
                .map(|(store, proposal)| {
                    let store = store.clone();
                    let barrier = barrier.clone();
                    scope.spawn(move || {
                        barrier.wait();
                        store.compare_and_swap(expected_revision, proposal)
                    })
                })
                .collect();
            barrier.wait();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("alias CAS thread").expect("alias CAS"))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| matches!(outcome, ProjectDocumentStoreCasOutcome::Applied { .. }))
                .count(),
            1
        );
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| {
                    matches!(outcome, ProjectDocumentStoreCasOutcome::Conflict { .. })
                })
                .count(),
            1
        );
        assert!(direct_path.with_extension("json.lock").is_file());
        drop(stores);
        drop(initializer);
        fs::remove_dir_all(directory).expect("remove alias directory");
    }

    #[cfg(windows)]
    #[test]
    fn production_lock_cannot_be_renamed_and_recreated_while_a_waiter_is_open() {
        let directory = test_directory("lock-replacement-red");
        let document_path = directory.join("project-document.json");
        let store = ProjectDocumentStore::new(&document_path);
        let original = store.load().expect("initialize replacement document");
        let proposals = ["test.replacementleft", "test.replacementright"].map(|key| {
            let mut proposal = original.document().clone();
            proposal
                .set_extension(
                    key,
                    serde_json::from_value::<ExtensionValue>(json!({"writer": key}))
                        .expect("replacement extension"),
                    "2026-08-10T00:00:00Z",
                )
                .expect("replacement proposal");
            ValidatedProjectDocument::new(proposal).expect("validated replacement proposal")
        });
        let proposal_paths = [
            directory.join("replacement-left.proposal.json"),
            directory.join("replacement-right.proposal.json"),
        ];
        let result_paths = [
            directory.join("replacement-left.result.txt"),
            directory.join("replacement-right.result.txt"),
        ];
        for (path, proposal) in proposal_paths.iter().zip(proposals.iter()) {
            write_exclusive(
                path,
                &serde_json::to_vec(proposal.document()).expect("replacement proposal JSON"),
            );
        }

        let holder_ready = directory.join("replacement-holder.ready");
        let holder_gate = directory.join("replacement-holder.gate");
        let mut holder = spawn_lock_replacement_child(&[
            (LOCK_REPLACEMENT_CHILD_MODE, "holder".to_owned()),
            (
                "TIMBRE_PROJECT_STORE_TEST_DOCUMENT_PATH",
                path_text(&document_path),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_CHILD_READY",
                path_text(&holder_ready),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_CHILD_GATE",
                path_text(&holder_gate),
            ),
        ]);
        wait_for_test_path(&holder_ready);

        let left_opened = directory.join("replacement-left.opened");
        let prewrite_ready = [
            directory.join("replacement-left.prewrite-ready"),
            directory.join("replacement-right.prewrite-ready"),
        ];
        let prewrite_gates = [
            directory.join("replacement-left.prewrite-gate"),
            directory.join("replacement-right.prewrite-gate"),
        ];
        let mut left = spawn_replacement_cas_child(
            &document_path,
            original.revision(),
            &proposal_paths[0],
            &result_paths[0],
            &prewrite_ready[0],
            &prewrite_gates[0],
            Some(&left_opened),
        );
        wait_for_test_path(&left_opened);

        let lock_path = document_path.with_extension("json.lock");
        let retired_lock_path = document_path.with_extension("json.lock.retired");
        let replacement_lock_path = document_path.with_extension("json.lock.replacement");
        write_exclusive(&replacement_lock_path, b"replacement lock identity");
        let rename_error = match fs::rename(&lock_path, &retired_lock_path) {
            Ok(()) => {
                OpenOptions::new()
                    .create_new(true)
                    .read(true)
                    .write(true)
                    .open(&lock_path)
                    .expect("recreate split lock path");
                None
            }
            Err(error) => Some(error),
        };
        let remove_error = rename_error
            .as_ref()
            .and_then(|_| fs::remove_file(&lock_path).err());
        let replace_error = rename_error.as_ref().map(|_| {
            replace_file_with_windows_api(&replacement_lock_path, &lock_path)
                .expect_err("an open production lock must deny ReplaceFile")
        });
        let recreate_error = rename_error.as_ref().and_then(|_| {
            OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .open(&lock_path)
                .err()
        });

        let mut right = spawn_replacement_cas_child(
            &document_path,
            original.revision(),
            &proposal_paths[1],
            &result_paths[1],
            &prewrite_ready[1],
            &prewrite_gates[1],
            None,
        );
        if rename_error.is_none() {
            wait_for_test_path(&prewrite_ready[1]);
            write_exclusive(&holder_gate, b"release");
            wait_for_test_path(&prewrite_ready[0]);
            write_exclusive(&prewrite_gates[0], b"write-left");
            assert!(left.wait().expect("wait left split writer").success());
            write_exclusive(&prewrite_gates[1], b"write-right");
            assert!(right.wait().expect("wait right split writer").success());
        } else {
            write_exclusive(&prewrite_gates[0], b"allow-left");
            write_exclusive(&prewrite_gates[1], b"allow-right");
            write_exclusive(&holder_gate, b"release");
            assert!(left.wait().expect("wait left contender").success());
            assert!(right.wait().expect("wait right contender").success());
        }
        assert!(holder.wait().expect("wait replacement holder").success());

        let results = result_paths.each_ref().map(|path| {
            fs::read_to_string(path)
                .unwrap_or_else(|error| panic!("read child result {}: {error}", path.display()))
        });
        let current = store.load().expect("load replacement result");
        eprintln!(
            "replacement timeline: rename_error={:?}, remove_error={:?}, replace_error={replace_error:?}, recreate_error={:?}, results={results:?}, current_revision={}, has_left={}, has_right={}",
            rename_error.as_ref().map(std::io::Error::raw_os_error),
            remove_error.as_ref().map(std::io::Error::raw_os_error),
            recreate_error.as_ref().map(std::io::Error::raw_os_error),
            current.revision().get(),
            current.extensions().contains_key("test.replacementleft"),
            current.extensions().contains_key("test.replacementright")
        );

        let rename_error = rename_error.expect(
            "an open production transaction handle must deny lock rename/recreate on Windows",
        );
        assert!(
            matches!(rename_error.raw_os_error(), Some(5 | 32)),
            "lock replacement must fail with access denied/sharing violation, got {rename_error}"
        );
        let remove_error = remove_error.expect("an open production transaction must deny remove");
        assert!(
            matches!(remove_error.raw_os_error(), Some(5 | 32)),
            "lock removal must fail with access denied/sharing violation, got {remove_error}"
        );
        assert!(
            matches!(replace_error, Some(5 | 32)),
            "ReplaceFile must fail with access denied/sharing violation, got {replace_error:?}"
        );
        let recreate_error = recreate_error
            .expect("the stable lock path must remain occupied after denied mutation");
        assert!(
            matches!(recreate_error.raw_os_error(), Some(80 | 183)),
            "same-path create-new must observe the stable lock, got {recreate_error}"
        );
        assert_eq!(
            results
                .iter()
                .filter(|result| result.as_str() == "applied")
                .count(),
            1,
            "replacement-safe CAS must have exactly one Applied: {results:?}"
        );
        assert_eq!(
            results
                .iter()
                .filter(|result| result.as_str() == "conflict:1")
                .count(),
            1,
            "replacement-safe CAS must have exactly one Conflict(current revision 1): {results:?}"
        );

        let missing_key = if current.extensions().contains_key("test.replacementleft") {
            "test.replacementright"
        } else {
            "test.replacementleft"
        };
        let mut merged = current.document().clone();
        merged
            .set_extension(
                missing_key,
                serde_json::from_value::<ExtensionValue>(json!({"writer": missing_key}))
                    .expect("merged replacement extension"),
                "2026-08-10T00:00:01Z",
            )
            .expect("merge replacement conflict");
        let merged = ValidatedProjectDocument::new(merged).expect("validated replacement merge");
        let committed = match store
            .compare_and_swap(current.revision(), &merged)
            .expect("replacement conflict merge retry")
        {
            ProjectDocumentStoreCasOutcome::Applied { document } => document,
            ProjectDocumentStoreCasOutcome::Conflict { .. } => {
                panic!("uncontended replacement conflict retry must apply")
            }
        };
        assert_eq!(committed.revision().get(), 2);

        let restarted = ProjectDocumentStore::new(&document_path);
        let final_document = restarted
            .load()
            .expect("restart after replacement conflict merge");
        assert_eq!(final_document.revision().get(), 2);
        assert!(
            final_document
                .extensions()
                .contains_key("test.replacementleft")
                && final_document
                    .extensions()
                    .contains_key("test.replacementright"),
            "the conflict merge must retain both independently proposed extensions"
        );
        assert!(lock_path.is_file(), "the stable lock must remain on disk");
        assert!(
            !retired_lock_path.exists(),
            "the stable lock must never move to the replacement path"
        );

        drop(restarted);
        drop(store);
        fs::remove_dir_all(&directory).expect("remove replacement test directory");
    }

    #[cfg(windows)]
    #[test]
    fn project_document_lock_replacement_child() {
        let Ok(mode) = std::env::var(LOCK_REPLACEMENT_CHILD_MODE) else {
            return;
        };
        match mode.as_str() {
            "holder" => {
                let document_path = required_test_path("TIMBRE_PROJECT_STORE_TEST_DOCUMENT_PATH");
                let ready_path = required_test_path("TIMBRE_PROJECT_STORE_TEST_CHILD_READY");
                let gate_path = required_test_path("TIMBRE_PROJECT_STORE_TEST_CHILD_GATE");
                let store = ProjectDocumentStore::new(document_path);
                let transaction = store
                    .acquire_transaction_lock()
                    .expect("acquire production transaction lock");
                write_exclusive(&ready_path, b"locked");
                wait_for_test_path(&gate_path);
                drop(transaction);
            }
            "cas" => {
                let document_path = required_test_path("TIMBRE_PROJECT_STORE_TEST_DOCUMENT_PATH");
                let proposal_path = required_test_path("TIMBRE_PROJECT_STORE_TEST_PROPOSAL_PATH");
                let result_path = required_test_path("TIMBRE_PROJECT_STORE_TEST_RESULT_PATH");
                let expected_revision = ProjectRevision::new(
                    std::env::var("TIMBRE_PROJECT_STORE_TEST_EXPECTED_REVISION")
                        .expect("replacement expected revision")
                        .parse()
                        .expect("replacement expected revision integer"),
                )
                .expect("safe replacement expected revision");
                let proposal: timbre_domain::ProjectDocument = serde_json::from_slice(
                    &fs::read(&proposal_path).expect("replacement proposal bytes"),
                )
                .expect("replacement proposal JSON");
                let proposal =
                    ValidatedProjectDocument::new(proposal).expect("validated child proposal");
                let store = ProjectDocumentStore::new(document_path);
                let result = match store.compare_and_swap(expected_revision, &proposal) {
                    Ok(ProjectDocumentStoreCasOutcome::Applied { .. }) => "applied".to_owned(),
                    Ok(ProjectDocumentStoreCasOutcome::Conflict { current }) => {
                        format!("conflict:{}", current.revision().get())
                    }
                    Err(error) => format!("storage_error:{error}"),
                };
                write_exclusive(&result_path, result.as_bytes());
            }
            _ => panic!("unknown lock replacement child mode: {mode}"),
        }
    }

    #[cfg(windows)]
    fn spawn_replacement_cas_child(
        document_path: &Path,
        expected_revision: ProjectRevision,
        proposal_path: &Path,
        result_path: &Path,
        prewrite_ready: &Path,
        prewrite_gate: &Path,
        lock_opened: Option<&Path>,
    ) -> Child {
        let mut environment = vec![
            (LOCK_REPLACEMENT_CHILD_MODE, "cas".to_owned()),
            (
                "TIMBRE_PROJECT_STORE_TEST_DOCUMENT_PATH",
                path_text(document_path),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_EXPECTED_REVISION",
                expected_revision.get().to_string(),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_PROPOSAL_PATH",
                path_text(proposal_path),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_RESULT_PATH",
                path_text(result_path),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_PREWRITE_READY",
                path_text(prewrite_ready),
            ),
            (
                "TIMBRE_PROJECT_STORE_TEST_PREWRITE_GATE",
                path_text(prewrite_gate),
            ),
        ];
        if let Some(lock_opened) = lock_opened {
            environment.push((
                "TIMBRE_PROJECT_STORE_TEST_LOCK_OPENED",
                path_text(lock_opened),
            ));
        }
        spawn_lock_replacement_child(&environment)
    }

    #[cfg(windows)]
    fn spawn_lock_replacement_child(environment: &[(&str, String)]) -> Child {
        let mut command = Command::new(std::env::current_exe().expect("current unit test binary"));
        command
            .args([
                "--exact",
                "project_document_store::tests::project_document_lock_replacement_child",
                "--nocapture",
                "--test-threads=1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for (name, value) in environment {
            command.env(name, value);
        }
        command.spawn().expect("spawn lock replacement child")
    }

    #[cfg(windows)]
    fn required_test_path(name: &str) -> PathBuf {
        PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("missing {name}")))
    }

    #[cfg(windows)]
    fn wait_for_test_path(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !path.exists() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {}",
                path.display()
            );
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[cfg(windows)]
    fn write_exclusive(path: &Path, bytes: &[u8]) {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .unwrap_or_else(|error| panic!("exclusive-create {}: {error}", path.display()));
        file.write_all(bytes)
            .unwrap_or_else(|error| panic!("write {}: {error}", path.display()));
        file.sync_all()
            .unwrap_or_else(|error| panic!("sync {}: {error}", path.display()));
    }

    #[cfg(windows)]
    fn path_text(path: &Path) -> String {
        path.to_str().expect("test path is Unicode").to_owned()
    }

    #[cfg(windows)]
    fn replace_file_with_windows_api(replacement: &Path, destination: &Path) -> Result<(), u32> {
        let backup = replacement.with_extension("replace-backup");
        let output = Command::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference='Stop'; try { [System.IO.File]::Replace($env:TIMBRE_REPLACEMENT_PATH, $env:TIMBRE_DESTINATION_PATH, $env:TIMBRE_REPLACE_BACKUP_PATH); exit 0 } catch { $code=$_.Exception.GetBaseException().HResult -band 0xffff; [Console]::Out.Write($code); exit 1 }",
            ])
            .env("TIMBRE_REPLACEMENT_PATH", replacement)
            .env("TIMBRE_DESTINATION_PATH", destination)
            .env("TIMBRE_REPLACE_BACKUP_PATH", backup)
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .expect("run Windows ReplaceFile test probe");
        if output.status.success() {
            return Ok(());
        }
        let raw_error = String::from_utf8(output.stdout)
            .expect("ReplaceFile error code is UTF-8")
            .trim()
            .parse::<u32>()
            .unwrap_or_else(|error| {
                panic!(
                    "parse ReplaceFile error code: {error}; stderr={}",
                    String::from_utf8_lossy(&output.stderr)
                )
            });
        Err(raw_error)
    }

    #[cfg(windows)]
    #[test]
    fn locked_handle_identity_matches_the_path_and_mismatch_fails_before_document_io() {
        let directory = test_directory("lock-handle-identity");
        fs::create_dir_all(&directory).expect("create identity test directory");
        let document_path = directory.join("project-document.json");
        let locked_path = directory.join("project-document.json.lock");
        let foreign_path = directory.join("foreign.json.lock");
        let locked = super::open_transaction_lock_file(&locked_path, true)
            .expect("open production-style identity lock");
        locked.lock().expect("lock identity fixture");
        let foreign = super::open_transaction_lock_file(&foreign_path, true)
            .expect("open foreign identity lock");

        super::validate_transaction_lock_path_identity(&locked, &locked_path)
            .expect("the locked handle and its canonical path have one identity");
        let error = super::validate_transaction_lock_path_identity(&locked, &foreign_path)
            .expect_err("a different path identity must fail closed");
        assert!(
            error
                .to_string()
                .contains("no longer identifies the locked file")
        );
        assert!(
            !document_path.exists(),
            "identity mismatch must fail before ProjectDocument read or write"
        );

        drop(foreign);
        File::unlock(&locked).expect("unlock identity fixture");
        drop(locked);
        fs::remove_dir_all(directory).expect("remove identity test directory");
    }

    #[test]
    fn managed_path_rejects_parent_traversal_and_special_document_or_lock_files() {
        let traversal_directory = test_directory("parent-traversal");
        let traversal = ProjectDocumentStore::new(
            traversal_directory
                .join("nested")
                .join("..")
                .join("project-document.json"),
        );
        assert!(traversal.load().is_err());

        let special_document_directory = test_directory("special-document");
        let special_document_path = special_document_directory.join("project-document.json");
        fs::create_dir_all(&special_document_path).expect("create directory at document path");
        assert!(
            ProjectDocumentStore::new(&special_document_path)
                .load()
                .is_err()
        );

        let special_lock_directory = test_directory("special-lock");
        fs::create_dir_all(&special_lock_directory).expect("create special lock root");
        let special_lock_path = special_lock_directory.join("project-document.json.lock");
        fs::create_dir(&special_lock_path).expect("create directory at lock path");
        assert!(
            ProjectDocumentStore::new(special_lock_directory.join("project-document.json"))
                .load()
                .is_err()
        );

        if traversal_directory.exists() {
            fs::remove_dir_all(traversal_directory).expect("remove traversal directory");
        }
        fs::remove_dir_all(special_document_directory).expect("remove special document directory");
        fs::remove_dir_all(special_lock_directory).expect("remove special lock directory");
    }

    #[test]
    fn managed_path_rejects_a_symlink_or_reparse_directory_component_when_supported() {
        let directory = test_directory("linked-parent");
        let target = directory.join("real");
        let linked = directory.join("linked");
        fs::create_dir_all(&target).expect("create symlink target");
        if let Err(error) = create_directory_symlink(&target, &linked) {
            if error.kind() == std::io::ErrorKind::PermissionDenied
                || error.raw_os_error() == Some(1314)
            {
                eprintln!(
                    "symlink/reparse path rejection fixture skipped: platform denied symlink creation"
                );
                fs::remove_dir_all(directory).expect("remove unsupported symlink directory");
                return;
            }
            panic!("create test directory symlink: {error}");
        }
        let error = ProjectDocumentStore::new(linked.join("project-document.json"))
            .load()
            .expect_err("linked managed path must fail closed");
        assert!(error.to_string().contains("link, reparse point"));
        fs::remove_dir_all(directory).expect("remove linked parent directory");
    }

    #[cfg(windows)]
    #[test]
    fn managed_paths_reject_windows_junction_reparse_points_without_a_privilege_skip() {
        let directory = test_directory("junction-parent");
        let parent_target = directory.join("parent-target");
        let parent_junction = directory.join("parent-junction");
        fs::create_dir_all(&parent_target).expect("create parent junction target");
        create_windows_junction(&parent_target, &parent_junction);

        let error = ProjectDocumentStore::new(parent_junction.join("project-document.json"))
            .load()
            .expect_err("junction managed parent must fail closed");
        assert!(error.to_string().contains("link, reparse point"));

        let document_root = directory.join("document-root");
        let document_target = directory.join("document-target");
        let document_junction = document_root.join("project-document.json");
        fs::create_dir_all(&document_root).expect("create document fixture root");
        fs::create_dir_all(&document_target).expect("create document junction target");
        create_windows_junction(&document_target, &document_junction);
        let error = ProjectDocumentStore::new(&document_junction)
            .load()
            .expect_err("junction project document must fail closed");
        assert!(error.to_string().contains("link, reparse point"));

        let lock_root = directory.join("lock-root");
        let lock_target = directory.join("lock-target");
        let lock_junction = lock_root.join("project-document.json.lock");
        fs::create_dir_all(&lock_root).expect("create lock fixture root");
        fs::create_dir_all(&lock_target).expect("create lock junction target");
        create_windows_junction(&lock_target, &lock_junction);
        let error = ProjectDocumentStore::new(lock_root.join("project-document.json"))
            .load()
            .expect_err("junction transaction lock must fail closed");
        assert!(error.to_string().contains("link, reparse point"));

        fs::remove_dir(&parent_junction).expect("remove parent junction without traversal");
        fs::remove_dir(&document_junction).expect("remove document junction without traversal");
        fs::remove_dir(&lock_junction).expect("remove lock junction without traversal");
        fs::remove_dir_all(directory).expect("remove junction test directory");
    }

    #[cfg(windows)]
    fn create_windows_junction(target: &Path, junction: &Path) {
        let output = Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&target)
            .stdin(Stdio::null())
            .output()
            .expect("run Windows junction fixture command");
        assert!(
            output.status.success(),
            "create mandatory junction fixture: stdout={}, stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[cfg(unix)]
    fn create_directory_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    #[cfg(windows)]
    fn create_directory_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_dir(target, link)
    }
}
