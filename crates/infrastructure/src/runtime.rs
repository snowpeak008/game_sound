use std::{
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
};

use timbre_application::ModelRuntimeMode;

#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;

pub const TIMBRE_DATA_DIRECTORY_ENV: &str = "TIMBRE_DATA_DIRECTORY";
pub const TIMBRE_CONTROLLER_OUTPUT_ROOT_ENV: &str = "TIMBRE_CONTROLLER_OUTPUT_ROOT";
pub const TIMBRE_RUNTIME_DIRECTORY_ENV: &str = "TIMBRE_RUNTIME_DIRECTORY";
pub const TIMBRE_MODEL_PACK_DIRECTORY_ENV: &str = "TIMBRE_MODEL_PACK_DIRECTORY";

const PORTABLE_RUNTIME_MARKER: &str = "timbre-portable-runtime.v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePaths {
    mode: ModelRuntimeMode,
    repository_root: PathBuf,
    runtime_directory: PathBuf,
    model_pack_directory: PathBuf,
    data_directory: PathBuf,
    controller_output_root: PathBuf,
}

impl RuntimePaths {
    /// Resolves the shared source-development or portable runtime paths used by desktop and MCP.
    ///
    /// # Errors
    ///
    /// Returns an error when a configured root is relative, missing, or cannot be created.
    pub fn resolve(compiled_repository_root: impl AsRef<Path>) -> Result<Self, io::Error> {
        let executable = std::env::current_exe().ok();
        Self::resolve_with_process_inputs(
            compiled_repository_root.as_ref(),
            executable.as_deref(),
            std::env::var_os(TIMBRE_RUNTIME_DIRECTORY_ENV).map(PathBuf::from),
            std::env::var_os(TIMBRE_MODEL_PACK_DIRECTORY_ENV).map(PathBuf::from),
            std::env::var_os(TIMBRE_DATA_DIRECTORY_ENV).map(PathBuf::from),
            std::env::var_os(TIMBRE_CONTROLLER_OUTPUT_ROOT_ENV).map(PathBuf::from),
        )
    }

    /// Resolves runtime paths from explicit, already-selected inputs.
    ///
    /// Production callers should normally use [`Self::resolve`], which reads
    /// the process environment and current executable. This entry point keeps
    /// the same validation and portable-detection rules while allowing
    /// integration tests and embedding composition roots to deterministically
    /// model a missing source checkout plus an EXE-adjacent portable runtime.
    /// It uses the normal default data/output children and does not read
    /// environment variables or alter production defaults.
    ///
    /// # Errors
    ///
    /// Returns an error when an explicit path is relative, not a directory, or
    /// cannot be created/canonicalized according to the normal runtime rules.
    pub fn resolve_with_explicit_inputs(
        compiled_repository_root: &Path,
        executable_path: Option<&Path>,
        configured_runtime_directory: Option<PathBuf>,
        configured_model_pack_directory: Option<PathBuf>,
    ) -> Result<Self, io::Error> {
        Self::resolve_with_process_inputs(
            compiled_repository_root,
            executable_path,
            configured_runtime_directory,
            configured_model_pack_directory,
            None,
            None,
        )
    }

    fn resolve_with_process_inputs(
        compiled_repository_root: &Path,
        executable_path: Option<&Path>,
        configured_runtime_directory: Option<PathBuf>,
        configured_model_pack_directory: Option<PathBuf>,
        configured_data_directory: Option<PathBuf>,
        configured_controller_output_root: Option<PathBuf>,
    ) -> Result<Self, io::Error> {
        let (mode, runtime_directory, repository_root) =
            if let Some(configured_runtime_directory) = configured_runtime_directory {
                let runtime_directory = canonical_directory(&configured_runtime_directory, false)
                    .map_err(|error| {
                    contextual_directory_error(
                        TIMBRE_RUNTIME_DIRECTORY_ENV,
                        &configured_runtime_directory,
                        error,
                    )
                })?;
                let repository_root = runtime_directory.clone();
                (
                    ModelRuntimeMode::Portable,
                    runtime_directory,
                    repository_root,
                )
            } else if let Some(portable_root) = executable_path
                .and_then(Path::parent)
                .filter(|candidate| is_portable_runtime_directory(candidate))
            {
                let runtime_directory = canonical_directory(portable_root, false)?;
                let repository_root = runtime_directory.clone();
                (
                    ModelRuntimeMode::Portable,
                    runtime_directory,
                    repository_root,
                )
            } else {
                // Source-development is the only fallback that relies on the compile-time
                // checkout path. A moved portable application must not need that path to exist.
                let repository_root = canonical_directory(compiled_repository_root, false)?;
                let runtime_directory = repository_root.clone();
                (
                    ModelRuntimeMode::SourceDevelopment,
                    runtime_directory,
                    repository_root,
                )
            };

        let data_directory = configured_directory(
            TIMBRE_DATA_DIRECTORY_ENV,
            configured_data_directory,
            &runtime_directory.join("app-data"),
        )?;
        let controller_output_root = configured_directory(
            TIMBRE_CONTROLLER_OUTPUT_ROOT_ENV,
            configured_controller_output_root,
            &data_directory.join("exports"),
        )?;
        let model_pack_directory = match configured_model_pack_directory {
            Some(configured_model_pack_directory) => {
                canonical_directory(&configured_model_pack_directory, true).map_err(|error| {
                    contextual_directory_error(
                        TIMBRE_MODEL_PACK_DIRECTORY_ENV,
                        &configured_model_pack_directory,
                        error,
                    )
                })?
            }
            None => canonical_child_directory(&runtime_directory, "modelpacks", true)?,
        };
        Ok(Self {
            mode,
            repository_root,
            runtime_directory,
            model_pack_directory,
            data_directory,
            controller_output_root,
        })
    }

    #[must_use]
    pub const fn mode(&self) -> ModelRuntimeMode {
        self.mode
    }

    #[must_use]
    pub fn repository_root(&self) -> &Path {
        &self.repository_root
    }

    /// Returns the movable software root. In source-development mode this is the repository root.
    #[must_use]
    pub fn runtime_directory(&self) -> &Path {
        &self.runtime_directory
    }

    /// Returns the canonical directory that contains unpacked versioned ModelPacks.
    #[must_use]
    pub fn model_pack_directory(&self) -> &Path {
        &self.model_pack_directory
    }

    #[must_use]
    pub fn data_directory(&self) -> &Path {
        &self.data_directory
    }

    #[must_use]
    pub fn controller_output_root(&self) -> &Path {
        &self.controller_output_root
    }
}

#[derive(Debug)]
pub struct RuntimeInstanceGuard {
    #[allow(dead_code)]
    file: File,
    path: PathBuf,
}

impl RuntimeInstanceGuard {
    /// Acquires an operating-system file-handle lock for one Timbre data root.
    ///
    /// # Errors
    ///
    /// Returns `AlreadyExists` when another Timbre process owns the same root.
    pub fn acquire(data_directory: impl AsRef<Path>) -> Result<Self, io::Error> {
        let data_directory = canonical_directory(data_directory.as_ref(), true)?;
        let path = data_directory.join("timbre.runtime.lock");
        let file = open_exclusive_lock(&path).map_err(|error| {
            if is_lock_contention(&error) {
                io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "another Timbre process already owns data directory {}",
                        data_directory.display()
                    ),
                )
            } else {
                io::Error::new(
                    error.kind(),
                    format!("open Timbre runtime lock {}: {error}", path.display()),
                )
            }
        })?;
        Ok(Self { file, path })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn is_lock_contention(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::AlreadyExists
    ) || cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}

fn configured_directory(
    environment_name: &str,
    configured_directory: Option<PathBuf>,
    fallback: &Path,
) -> Result<PathBuf, io::Error> {
    let configured = configured_directory.unwrap_or_else(|| fallback.to_owned());
    canonical_directory(&configured, true)
        .map_err(|error| contextual_directory_error(environment_name, &configured, error))
}

fn contextual_directory_error(
    environment_name: &str,
    configured: &Path,
    error: io::Error,
) -> io::Error {
    io::Error::new(
        error.kind(),
        format!(
            "resolve {environment_name} {}: {error}",
            configured.display()
        ),
    )
}

fn canonical_directory(path: &Path, create: bool) -> Result<PathBuf, io::Error> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("runtime directory must be absolute: {}", path.display()),
        ));
    }
    if create {
        fs::create_dir_all(path)?;
    }
    let canonical = fs::canonicalize(path)?;
    if !canonical.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("runtime path is not a directory: {}", canonical.display()),
        ));
    }
    Ok(canonical)
}

fn canonical_child_directory(
    parent: &Path,
    child_name: &str,
    create: bool,
) -> Result<PathBuf, io::Error> {
    let child = canonical_directory(&parent.join(child_name), create)?;
    child.strip_prefix(parent).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "runtime child directory resolves outside runtime root: {}",
                child.display()
            ),
        )
    })?;
    Ok(child)
}

fn is_portable_runtime_directory(candidate: &Path) -> bool {
    candidate.join(PORTABLE_RUNTIME_MARKER).is_file()
        || (candidate.join("runtime").is_dir()
            && candidate.join("workers").is_dir()
            && candidate.join("modelpacks").is_dir())
}

#[cfg(windows)]
fn open_exclusive_lock(path: &Path) -> Result<File, io::Error> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .share_mode(0)
        .open(path)
}

#[cfg(not(windows))]
fn open_exclusive_lock(path: &Path) -> Result<File, io::Error> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(not(windows))]
impl Drop for RuntimeInstanceGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use timbre_application::ModelRuntimeMode;

    use super::{RuntimeInstanceGuard, RuntimePaths, canonical_directory};

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "timbre-runtime-paths-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create runtime test root");
        root
    }

    #[test]
    fn default_runtime_paths_stay_below_the_repository() {
        let root = root("default");
        let paths = RuntimePaths::resolve(&root).expect("runtime paths");
        let canonical_root = fs::canonicalize(&root).expect("canonical test root");

        assert_eq!(paths.mode(), ModelRuntimeMode::SourceDevelopment);
        assert_eq!(paths.repository_root(), canonical_root);
        assert_eq!(paths.runtime_directory(), canonical_root);
        assert_eq!(
            paths.model_pack_directory(),
            canonical_root.join("modelpacks")
        );
        assert_eq!(paths.data_directory(), canonical_root.join("app-data"));
        assert_eq!(
            paths.controller_output_root(),
            canonical_root.join("app-data").join("exports")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn portable_layout_uses_its_own_runtime_and_model_pack_roots() {
        let source_root = root("source");
        let portable_root = root("portable");
        fs::create_dir_all(portable_root.join("runtime")).expect("portable runtime directory");
        fs::create_dir_all(portable_root.join("workers")).expect("portable workers directory");
        fs::create_dir_all(portable_root.join("modelpacks")).expect("portable ModelPack directory");
        let executable = portable_root.join("Timbre.exe");
        fs::write(&executable, b"fixture executable").expect("portable executable");

        let paths =
            RuntimePaths::resolve_with_explicit_inputs(&source_root, Some(&executable), None, None)
                .expect("portable runtime paths");

        let canonical_portable_root = fs::canonicalize(&portable_root).expect("portable root");
        assert_eq!(paths.mode(), ModelRuntimeMode::Portable);
        assert_eq!(paths.runtime_directory(), canonical_portable_root);
        assert_eq!(paths.repository_root(), canonical_portable_root);
        assert_eq!(
            paths.model_pack_directory(),
            canonical_portable_root.join("modelpacks")
        );

        let _ = fs::remove_dir_all(source_root);
        let _ = fs::remove_dir_all(portable_root);
    }

    #[test]
    fn portable_roots_do_not_require_the_compiled_source_checkout() {
        let fixture_root = root("portable-without-source");
        let missing_compiled_root = fixture_root.join("missing-compiled-checkout");
        let portable_root = fixture_root.join("portable");
        fs::create_dir_all(portable_root.join("runtime")).expect("portable runtime directory");
        fs::create_dir_all(portable_root.join("workers")).expect("portable workers directory");
        fs::create_dir_all(portable_root.join("modelpacks")).expect("portable ModelPack directory");
        let executable = portable_root.join("Timbre.exe");
        fs::write(&executable, b"fixture executable").expect("portable executable");

        let explicitly_configured = RuntimePaths::resolve_with_explicit_inputs(
            &missing_compiled_root,
            None,
            Some(portable_root.clone()),
            None,
        )
        .expect("explicit portable runtime without source checkout");
        let automatically_discovered = RuntimePaths::resolve_with_explicit_inputs(
            &missing_compiled_root,
            Some(&executable),
            None,
            None,
        )
        .expect("exe-adjacent portable runtime without source checkout");
        let canonical_portable_root = fs::canonicalize(&portable_root).expect("portable root");

        for paths in [explicitly_configured, automatically_discovered] {
            assert_eq!(paths.mode(), ModelRuntimeMode::Portable);
            assert_eq!(paths.runtime_directory(), canonical_portable_root);
            assert_eq!(paths.repository_root(), canonical_portable_root);
            assert_eq!(
                paths.model_pack_directory(),
                canonical_portable_root.join("modelpacks")
            );
        }

        let _ = fs::remove_dir_all(fixture_root);
    }

    #[test]
    fn relative_runtime_directories_are_rejected() {
        assert!(canonical_directory(PathBuf::from("relative").as_path(), true).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn one_data_root_allows_only_one_live_process_guard() {
        let root = root("instance");
        let first = RuntimeInstanceGuard::acquire(&root).expect("first guard");
        let second = RuntimeInstanceGuard::acquire(&root).expect_err("second guard must fail");
        assert_eq!(second.kind(), std::io::ErrorKind::AlreadyExists);
        drop(first);
        RuntimeInstanceGuard::acquire(&root).expect("guard after release");
        let _ = fs::remove_dir_all(root);
    }
}
