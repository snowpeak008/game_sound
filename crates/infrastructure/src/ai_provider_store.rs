use std::{
    collections::HashSet,
    fmt,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use serde::{Deserialize, Serialize};
use timbre_application::{
    AiProvider, AiProviderError, AiProviderErrorCode, AiProviderStorePort, AiProviderType,
};

#[cfg(unix)]
use std::fs::File;

const STORE_SCHEMA_VERSION: u32 = 2;
const CREDENTIAL_SERVICE: &str = "com.timbre.desktop.prompt-provider";
static STORE_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(1);

trait SecretVault: fmt::Debug + Send + Sync {
    fn get(&self, provider_id: &str) -> Result<Option<String>, AiProviderError>;
    fn set(&self, provider_id: &str, secret: &str) -> Result<(), AiProviderError>;
    fn delete(&self, provider_id: &str) -> Result<(), AiProviderError>;
}

#[derive(Debug, Default)]
struct PlatformSecretVault;

#[cfg(windows)]
impl PlatformSecretVault {
    fn entry(provider_id: &str) -> Result<keyring::v1::Entry, AiProviderError> {
        keyring::v1::Entry::new(CREDENTIAL_SERVICE, provider_id)
            .map_err(|error| credential_error("open", provider_id, error))
    }
}

#[cfg(windows)]
impl SecretVault for PlatformSecretVault {
    fn get(&self, provider_id: &str) -> Result<Option<String>, AiProviderError> {
        match Self::entry(provider_id)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(error) => Err(credential_error("read", provider_id, error)),
        }
    }

    fn set(&self, provider_id: &str, secret: &str) -> Result<(), AiProviderError> {
        Self::entry(provider_id)?
            .set_password(secret)
            .map_err(|error| credential_error("save", provider_id, error))
    }

    fn delete(&self, provider_id: &str) -> Result<(), AiProviderError> {
        match Self::entry(provider_id)?.delete_credential() {
            Ok(()) | Err(keyring::v1::Error::NoEntry) => Ok(()),
            Err(error) => Err(credential_error("delete", provider_id, error)),
        }
    }
}

#[cfg(not(windows))]
impl SecretVault for PlatformSecretVault {
    fn get(&self, provider_id: &str) -> Result<Option<String>, AiProviderError> {
        Err(unsupported_credential_store(provider_id))
    }

    fn set(&self, provider_id: &str, _secret: &str) -> Result<(), AiProviderError> {
        Err(unsupported_credential_store(provider_id))
    }

    fn delete(&self, provider_id: &str) -> Result<(), AiProviderError> {
        Err(unsupported_credential_store(provider_id))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProviderStoreDocument {
    schema_version: u32,
    providers: Vec<ProviderMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProviderMetadata {
    id: String,
    name: String,
    provider_type: AiProviderType,
    base_url: String,
    model: String,
    is_default: bool,
    has_api_key: bool,
}

impl ProviderMetadata {
    fn from_provider(provider: &AiProvider) -> Self {
        Self {
            id: provider.id.clone(),
            name: provider.name.clone(),
            provider_type: provider.provider_type,
            base_url: provider.base_url.clone(),
            model: provider.model.clone(),
            is_default: provider.is_default,
            has_api_key: !provider.api_key.is_empty(),
        }
    }

    fn hydrate(self, vault: &dyn SecretVault) -> Result<AiProvider, AiProviderError> {
        let api_key = if self.has_api_key {
            vault.get(&self.id)?.ok_or_else(|| {
                AiProviderError::new(
                    AiProviderErrorCode::InvalidStoredData,
                    format!(
                        "prompt provider {} expects an API key, but its Windows credential is missing",
                        self.id
                    ),
                )
            })?
        } else {
            String::new()
        };
        Ok(AiProvider {
            id: self.id,
            name: self.name,
            provider_type: self.provider_type,
            api_key,
            base_url: self.base_url,
            model: self.model,
            is_default: self.is_default,
        })
    }
}

/// Atomic metadata repository for global prompt-provider settings. API keys are
/// stored separately in the platform credential manager.
#[derive(Debug)]
pub struct AiProviderStore {
    path: PathBuf,
    vault: Arc<dyn SecretVault>,
    write_lock: Mutex<()>,
}

impl AiProviderStore {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_secret_vault(path, Arc::new(PlatformSecretVault))
    }

    fn with_secret_vault(path: impl Into<PathBuf>, vault: Arc<dyn SecretVault>) -> Self {
        Self {
            path: path.into(),
            vault,
            write_lock: Mutex::new(()),
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn load_providers(&self) -> Result<Vec<AiProvider>, AiProviderError> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.recover_interrupted_replace()?;
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let bytes =
            fs::read(&self.path).map_err(|error| storage_error("read", &self.path, error))?;

        if let Ok(document) = serde_json::from_slice::<ProviderStoreDocument>(&bytes) {
            return self.hydrate_document(document);
        }

        // One-time migration for the first uncommitted expert-mode format, which
        // serialized the whole provider array including plaintext `apiKey`.
        let legacy: Vec<AiProvider> = serde_json::from_slice(&bytes).map_err(|error| {
            AiProviderError::new(
                AiProviderErrorCode::InvalidStoredData,
                format!(
                    "parse prompt provider settings {}: {error}",
                    self.path.display()
                ),
            )
        })?;
        for provider in &legacy {
            if !provider.api_key.is_empty() {
                self.vault.set(&provider.id, &provider.api_key)?;
            }
        }
        self.write_document_locked(&document_from_providers(&legacy))?;
        Ok(legacy)
    }

    fn hydrate_document(
        &self,
        document: ProviderStoreDocument,
    ) -> Result<Vec<AiProvider>, AiProviderError> {
        if document.schema_version != STORE_SCHEMA_VERSION {
            return Err(AiProviderError::new(
                AiProviderErrorCode::InvalidStoredData,
                format!(
                    "unsupported prompt provider settings schema version: {}",
                    document.schema_version
                ),
            ));
        }
        document
            .providers
            .into_iter()
            .map(|metadata| metadata.hydrate(self.vault.as_ref()))
            .collect()
    }

    fn save_providers(&self, providers: &[AiProvider]) -> Result<(), AiProviderError> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.recover_interrupted_replace()?;

        let previous_ids = self.previous_provider_ids_locked()?;
        for provider in providers {
            if !provider.api_key.is_empty() {
                self.vault.set(&provider.id, &provider.api_key)?;
            }
        }

        self.write_document_locked(&document_from_providers(providers))?;

        let retained_ids: HashSet<&str> = providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect();
        for provider in providers {
            if provider.api_key.is_empty() {
                self.vault.delete(&provider.id)?;
            }
        }
        for removed_id in previous_ids {
            if !retained_ids.contains(removed_id.as_str()) {
                self.vault.delete(&removed_id)?;
            }
        }
        Ok(())
    }

    fn previous_provider_ids_locked(&self) -> Result<HashSet<String>, AiProviderError> {
        if !self.path.exists() {
            return Ok(HashSet::new());
        }
        let bytes =
            fs::read(&self.path).map_err(|error| storage_error("read", &self.path, error))?;
        if let Ok(document) = serde_json::from_slice::<ProviderStoreDocument>(&bytes) {
            return Ok(document
                .providers
                .into_iter()
                .map(|provider| provider.id)
                .collect());
        }
        let legacy: Vec<AiProvider> = serde_json::from_slice(&bytes).map_err(|error| {
            AiProviderError::new(
                AiProviderErrorCode::InvalidStoredData,
                format!(
                    "parse previous prompt provider settings {}: {error}",
                    self.path.display()
                ),
            )
        })?;
        Ok(legacy.into_iter().map(|provider| provider.id).collect())
    }

    fn write_document_locked(
        &self,
        document: &ProviderStoreDocument,
    ) -> Result<(), AiProviderError> {
        let mut bytes = serde_json::to_vec_pretty(document).map_err(|error| {
            AiProviderError::storage(format!("serialize prompt provider metadata: {error}"))
        })?;
        bytes.push(b'\n');

        let parent = self.path.parent().ok_or_else(|| {
            AiProviderError::storage(format!(
                "prompt provider settings path has no parent: {}",
                self.path.display()
            ))
        })?;
        fs::create_dir_all(parent)
            .map_err(|error| storage_error("create directory", parent, error))?;

        let temp_path = self.temp_path();
        let write_result = (|| -> Result<(), AiProviderError> {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp_path)
                .map_err(|error| storage_error("create temporary settings", &temp_path, error))?;
            file.write_all(&bytes)
                .map_err(|error| storage_error("write temporary settings", &temp_path, error))?;
            file.sync_all()
                .map_err(|error| storage_error("sync temporary settings", &temp_path, error))?;
            drop(file);
            self.replace_from_temp(&temp_path)?;
            sync_parent_directory(parent)?;
            Ok(())
        })();
        if write_result.is_err() {
            let _ = fs::remove_file(&temp_path);
        }
        write_result
    }

    fn replace_from_temp(&self, temp_path: &Path) -> Result<(), AiProviderError> {
        if !self.path.exists() {
            return fs::rename(temp_path, &self.path).map_err(|error| {
                storage_error("commit prompt provider settings", &self.path, error)
            });
        }

        let backup_path = self.backup_path();
        if backup_path.exists() {
            fs::remove_file(&backup_path)
                .map_err(|error| storage_error("remove stale backup", &backup_path, error))?;
        }
        fs::rename(&self.path, &backup_path)
            .map_err(|error| storage_error("stage previous settings", &self.path, error))?;
        if let Err(error) = fs::rename(temp_path, &self.path) {
            let restore_error = fs::rename(&backup_path, &self.path).err();
            return Err(AiProviderError::storage(match restore_error {
                Some(restore_error) => format!(
                    "commit prompt provider settings {}: {error}; restore previous settings: {restore_error}",
                    self.path.display()
                ),
                None => format!(
                    "commit prompt provider settings {}: {error}",
                    self.path.display()
                ),
            }));
        }
        fs::remove_file(&backup_path)
            .map_err(|error| storage_error("remove settings backup", &backup_path, error))?;
        Ok(())
    }

    fn recover_interrupted_replace(&self) -> Result<(), AiProviderError> {
        let backup_path = self.backup_path();
        if !self.path.exists() && backup_path.exists() {
            fs::rename(&backup_path, &self.path).map_err(|error| {
                storage_error("recover prompt provider settings", &self.path, error)
            })?;
        }
        Ok(())
    }

    fn backup_path(&self) -> PathBuf {
        self.path.with_extension("json.backup")
    }

    fn temp_path(&self) -> PathBuf {
        let sequence = STORE_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        self.path
            .with_extension(format!("json.tmp-{}-{sequence}", std::process::id()))
    }
}

impl AiProviderStorePort for AiProviderStore {
    fn load(&self) -> Result<Vec<AiProvider>, AiProviderError> {
        self.load_providers()
    }

    fn save(&self, providers: &[AiProvider]) -> Result<(), AiProviderError> {
        self.save_providers(providers)
    }
}

#[must_use]
pub fn ai_provider_path(data_directory: impl AsRef<Path>) -> PathBuf {
    data_directory.as_ref().join("providers.json")
}

fn document_from_providers(providers: &[AiProvider]) -> ProviderStoreDocument {
    ProviderStoreDocument {
        schema_version: STORE_SCHEMA_VERSION,
        providers: providers
            .iter()
            .map(ProviderMetadata::from_provider)
            .collect(),
    }
}

fn storage_error(action: &str, path: &Path, error: io::Error) -> AiProviderError {
    AiProviderError::storage(format!("{action} {}: {error}", path.display()))
}

#[cfg(windows)]
fn credential_error(action: &str, provider_id: &str, error: keyring::v1::Error) -> AiProviderError {
    AiProviderError::storage(format!(
        "{action} Windows credential for prompt provider {provider_id}: {error}"
    ))
}

#[cfg(not(windows))]
fn unsupported_credential_store(provider_id: &str) -> AiProviderError {
    AiProviderError::storage(format!(
        "prompt provider {provider_id} requires Windows Credential Manager"
    ))
}

#[cfg(unix)]
fn sync_parent_directory(parent: &Path) -> Result<(), AiProviderError> {
    File::open(parent)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| storage_error("sync prompt provider settings directory", parent, error))
}

#[cfg(not(unix))]
fn sync_parent_directory(_parent: &Path) -> Result<(), AiProviderError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        fs,
        path::PathBuf,
        sync::{
            Arc, Mutex,
            atomic::{AtomicU64, Ordering},
        },
    };

    use timbre_application::{AiProvider, AiProviderStorePort, AiProviderType};

    use super::{AiProviderError, AiProviderStore, SecretVault, ai_provider_path};

    static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(1);

    #[derive(Debug, Default)]
    struct MemoryVault {
        secrets: Mutex<HashMap<String, String>>,
    }

    impl SecretVault for MemoryVault {
        fn get(&self, provider_id: &str) -> Result<Option<String>, AiProviderError> {
            Ok(self
                .secrets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(provider_id)
                .cloned())
        }

        fn set(&self, provider_id: &str, secret: &str) -> Result<(), AiProviderError> {
            self.secrets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(provider_id.to_owned(), secret.to_owned());
            Ok(())
        }

        fn delete(&self, provider_id: &str) -> Result<(), AiProviderError> {
            self.secrets
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(provider_id);
            Ok(())
        }
    }

    fn test_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "timbre-prompt-provider-store-{name}-{}-{}",
            std::process::id(),
            TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn provider(id: &str, api_key: &str) -> AiProvider {
        AiProvider {
            id: id.to_owned(),
            name: "DeepSeek".to_owned(),
            provider_type: AiProviderType::OpenAiCompatible,
            api_key: api_key.to_owned(),
            base_url: "https://api.deepseek.com/v1".to_owned(),
            model: "deepseek-chat".to_owned(),
            is_default: true,
        }
    }

    fn store(directory: &PathBuf, vault: Arc<MemoryVault>) -> AiProviderStore {
        AiProviderStore::with_secret_vault(ai_provider_path(directory), vault)
    }

    #[test]
    fn missing_file_loads_an_empty_provider_list() {
        let directory = test_directory("missing");
        let vault = Arc::new(MemoryVault::default());
        let store = store(&directory, vault);

        assert!(store.load().expect("load missing settings").is_empty());
        assert!(!store.path().exists());
    }

    #[test]
    fn metadata_round_trip_never_writes_or_returns_a_serialized_secret() {
        let directory = test_directory("roundtrip");
        let vault = Arc::new(MemoryVault::default());
        let store = store(&directory, vault.clone());
        store
            .save(&[provider("deepseek", "secret-value")])
            .expect("save provider metadata");

        let text = fs::read_to_string(store.path()).expect("read metadata");
        assert!(!text.contains("secret-value"));
        assert!(!text.contains("apiKey"));
        assert!(text.contains("\"hasApiKey\": true"));
        assert_eq!(
            store.load().expect("load provider metadata"),
            [provider("deepseek", "secret-value")]
        );
        assert_eq!(
            vault
                .get("deepseek")
                .expect("read memory credential")
                .as_deref(),
            Some("secret-value")
        );
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn legacy_plaintext_array_is_migrated_on_first_load() {
        let directory = test_directory("legacy");
        fs::create_dir_all(&directory).expect("create test directory");
        let path = ai_provider_path(&directory);
        fs::write(
            &path,
            r#"[{
                "id":"deepseek",
                "name":"DeepSeek",
                "providerType":"open_ai_compatible",
                "apiKey":"legacy-secret",
                "baseUrl":"https://api.deepseek.com/v1",
                "model":"deepseek-chat",
                "isDefault":true
            }]"#,
        )
        .expect("write legacy settings");
        let vault = Arc::new(MemoryVault::default());
        let store = store(&directory, vault.clone());

        let loaded = store.load().expect("migrate legacy settings");
        assert_eq!(loaded[0].api_key, "legacy-secret");
        let migrated = fs::read_to_string(&path).expect("read migrated metadata");
        assert!(!migrated.contains("legacy-secret"));
        assert!(!migrated.contains("apiKey"));
        assert_eq!(
            vault
                .get("deepseek")
                .expect("read migrated credential")
                .as_deref(),
            Some("legacy-secret")
        );
        fs::remove_dir_all(directory).expect("remove test directory");
    }

    #[test]
    fn replacement_and_removal_leave_complete_metadata_and_delete_credentials() {
        let directory = test_directory("atomic");
        let vault = Arc::new(MemoryVault::default());
        let store = store(&directory, vault.clone());
        store
            .save(&[provider("deepseek", "secret")])
            .expect("first save");
        let mut updated = provider("deepseek", "secret-2");
        updated.model = "deepseek-reasoner".to_owned();
        store.save(&[updated]).expect("replace settings");

        let value: serde_json::Value = serde_json::from_slice(
            &fs::read(store.path()).expect("read committed provider metadata"),
        )
        .expect("complete JSON");
        assert_eq!(value["schemaVersion"], 2);
        let files: Vec<_> = fs::read_dir(&directory)
            .expect("read settings directory")
            .map(|entry| entry.expect("directory entry").file_name())
            .collect();
        assert_eq!(files, ["providers.json"]);

        store.save(&[]).expect("remove providers");
        assert_eq!(vault.get("deepseek").expect("read credential"), None);
        fs::remove_dir_all(directory).expect("remove test directory");
    }
}
