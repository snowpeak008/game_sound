use std::{
    collections::HashSet,
    fmt::{self, Display, Formatter},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};

/// User-managed text-generation provider used only to write expert-mode prompts.
///
/// The type is deliberately deserialize-only: API keys may enter through an IPC
/// command, but must never be serialized back to the frontend or into settings
/// JSON by accident.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProvider {
    pub id: String,
    pub name: String,
    pub provider_type: AiProviderType,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub is_default: bool,
}

impl fmt::Debug for AiProvider {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AiProvider")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("provider_type", &self.provider_type)
            .field(
                "api_key",
                &self
                    .api_key
                    .is_empty()
                    .then_some("<empty>")
                    .unwrap_or("<redacted>"),
            )
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("is_default", &self.is_default)
            .finish()
    }
}

/// Wire protocol used by an AI provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderType {
    OpenAiCompatible,
    Anthropic,
}

/// Network boundary used only to write a text prompt package for expert mode.
///
/// Implementations must not generate audio, choose a music-generation runtime,
/// download assets, or participate in any generation fallback.
pub trait PromptWriterPort: Send + Sync {
    fn write_prompt(
        &self,
        provider: &AiProvider,
        system: &str,
        user: &str,
    ) -> Result<String, AiError>;
}

/// Errors produced before, during, or after an AI chat request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    Configuration(String),
    Transport(String),
    HttpStatus(u16),
    InvalidResponse(String),
}

impl AiError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::Configuration(_) => "AI_PROVIDER_CONFIGURATION_INVALID",
            Self::Transport(_) => "AI_PROVIDER_REQUEST_FAILED",
            Self::HttpStatus(_) => "AI_PROVIDER_HTTP_STATUS",
            Self::InvalidResponse(_) => "AI_PROVIDER_RESPONSE_INVALID",
        }
    }
}

impl Display for AiError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration(message)
            | Self::Transport(message)
            | Self::InvalidResponse(message) => formatter.write_str(message),
            Self::HttpStatus(status) => {
                write!(formatter, "AI provider returned HTTP status {status}")
            }
        }
    }
}

impl std::error::Error for AiError {}

/// Persistent repository boundary for global AI-provider settings.
pub trait AiProviderStorePort: Send + Sync {
    fn load(&self) -> Result<Vec<AiProvider>, AiProviderError>;
    fn save(&self, providers: &[AiProvider]) -> Result<(), AiProviderError>;
}

/// Stable failure categories exposed by provider CRUD commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderErrorCode {
    InvalidProvider,
    DuplicateId,
    NotFound,
    InvalidStoredData,
    Storage,
}

impl AiProviderErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidProvider => "AI_PROVIDER_INVALID",
            Self::DuplicateId => "AI_PROVIDER_DUPLICATE_ID",
            Self::NotFound => "AI_PROVIDER_NOT_FOUND",
            Self::InvalidStoredData => "AI_PROVIDER_STORED_DATA_INVALID",
            Self::Storage => "AI_PROVIDER_STORAGE_FAILED",
        }
    }
}

/// Error returned by provider validation, persistence, and CRUD operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProviderError {
    code: AiProviderErrorCode,
    message: String,
}

impl AiProviderError {
    #[must_use]
    pub fn new(code: AiProviderErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    #[must_use]
    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(AiProviderErrorCode::Storage, message)
    }

    #[must_use]
    pub const fn code(&self) -> AiProviderErrorCode {
        self.code
    }

    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        self.code.as_str()
    }
}

impl Display for AiProviderError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for AiProviderError {}

/// Application service that owns provider-list invariants and CRUD semantics.
#[derive(Clone)]
pub struct AiProviderService {
    store: Arc<dyn AiProviderStorePort>,
    mutation_lock: Arc<Mutex<()>>,
}

impl fmt::Debug for AiProviderService {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AiProviderService")
            .finish_non_exhaustive()
    }
}

impl AiProviderService {
    #[must_use]
    pub fn new(store: Arc<dyn AiProviderStorePort>) -> Self {
        Self {
            store,
            mutation_lock: Arc::new(Mutex::new(())),
        }
    }

    /// Lists every provider in its persisted order.
    pub fn list(&self) -> Result<Vec<AiProvider>, AiProviderError> {
        let providers = self.store.load()?;
        validate_collection(&providers)?;
        Ok(providers)
    }

    /// Adds a provider. The first provider automatically becomes the default.
    pub fn add(&self, provider: AiProvider) -> Result<AiProvider, AiProviderError> {
        let _guard = self
            .mutation_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut providers = self.store.load()?;
        validate_collection(&providers)?;
        let mut provider = normalize_provider(provider);
        validate_provider(&provider)?;
        if providers
            .iter()
            .any(|candidate| candidate.id == provider.id)
        {
            return Err(AiProviderError::new(
                AiProviderErrorCode::DuplicateId,
                format!("AI provider id already exists: {}", provider.id),
            ));
        }

        if providers.is_empty() || provider.is_default {
            for candidate in &mut providers {
                candidate.is_default = false;
            }
            provider.is_default = true;
        }
        providers.push(provider.clone());
        validate_collection(&providers)?;
        self.store.save(&providers)?;
        Ok(provider)
    }

    /// Updates provider fields. A default provider remains default unless another
    /// provider is explicitly promoted.
    pub fn update(&self, provider: AiProvider) -> Result<AiProvider, AiProviderError> {
        let _guard = self
            .mutation_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut providers = self.store.load()?;
        validate_collection(&providers)?;
        let mut provider = normalize_provider(provider);
        validate_provider(&provider)?;
        let existing_index = providers
            .iter()
            .position(|candidate| candidate.id == provider.id)
            .ok_or_else(|| not_found(&provider.id))?;

        // An empty key on update means "keep the securely stored credential".
        // The frontend never receives the existing secret and therefore cannot
        // echo it back during an ordinary metadata edit.
        if provider.api_key.is_empty() {
            provider
                .api_key
                .clone_from(&providers[existing_index].api_key);
        }

        if provider.is_default {
            for candidate in &mut providers {
                candidate.is_default = false;
            }
        } else {
            provider.is_default = providers[existing_index].is_default;
        }
        providers[existing_index] = provider.clone();
        validate_collection(&providers)?;
        self.store.save(&providers)?;
        Ok(provider)
    }

    /// Removes a provider and promotes the next persisted provider when needed.
    pub fn remove(&self, id: &str) -> Result<(), AiProviderError> {
        let _guard = self
            .mutation_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut providers = self.store.load()?;
        validate_collection(&providers)?;
        let index = providers
            .iter()
            .position(|candidate| candidate.id == id)
            .ok_or_else(|| not_found(id))?;
        let removed_default = providers[index].is_default;
        providers.remove(index);
        if removed_default && let Some(next) = providers.first_mut() {
            next.is_default = true;
        }
        validate_collection(&providers)?;
        self.store.save(&providers)
    }

    /// Makes exactly one provider the global default.
    pub fn set_default(&self, id: &str) -> Result<AiProvider, AiProviderError> {
        let _guard = self
            .mutation_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut providers = self.store.load()?;
        validate_collection(&providers)?;
        if !providers.iter().any(|candidate| candidate.id == id) {
            return Err(not_found(id));
        }
        let mut selected = None;
        for provider in &mut providers {
            provider.is_default = provider.id == id;
            if provider.is_default {
                selected = Some(provider.clone());
            }
        }
        validate_collection(&providers)?;
        self.store.save(&providers)?;
        selected.ok_or_else(|| not_found(id))
    }
}

fn normalize_provider(mut provider: AiProvider) -> AiProvider {
    provider.id = provider.id.trim().to_owned();
    provider.name = provider.name.trim().to_owned();
    provider.api_key = provider.api_key.trim().to_owned();
    provider.base_url = provider.base_url.trim().to_owned();
    provider.model = provider.model.trim().to_owned();
    provider
}

fn validate_provider(provider: &AiProvider) -> Result<(), AiProviderError> {
    validate_text_field("id", &provider.id, 128)?;
    validate_text_field("name", &provider.name, 256)?;
    validate_text_field("model", &provider.model, 256)?;
    if provider.id.chars().any(char::is_control) {
        return Err(invalid_provider("id contains control characters"));
    }
    if provider.base_url.chars().any(char::is_control) {
        return Err(invalid_provider("baseUrl contains control characters"));
    }
    Ok(())
}

fn validate_text_field(name: &str, value: &str, maximum: usize) -> Result<(), AiProviderError> {
    if value.is_empty() {
        return Err(invalid_provider(format!("{name} must not be empty")));
    }
    if value.len() > maximum {
        return Err(invalid_provider(format!(
            "{name} must not exceed {maximum} bytes"
        )));
    }
    Ok(())
}

fn validate_collection(providers: &[AiProvider]) -> Result<(), AiProviderError> {
    let mut ids = HashSet::with_capacity(providers.len());
    let mut default_count = 0usize;
    for provider in providers {
        validate_provider(provider).map_err(|error| {
            AiProviderError::new(
                AiProviderErrorCode::InvalidStoredData,
                format!("invalid stored AI provider: {error}"),
            )
        })?;
        if !ids.insert(provider.id.as_str()) {
            return Err(AiProviderError::new(
                AiProviderErrorCode::InvalidStoredData,
                format!("stored AI provider id is duplicated: {}", provider.id),
            ));
        }
        default_count += usize::from(provider.is_default);
    }
    if !providers.is_empty() && default_count != 1 {
        return Err(AiProviderError::new(
            AiProviderErrorCode::InvalidStoredData,
            "stored AI providers must contain exactly one default",
        ));
    }
    Ok(())
}

fn invalid_provider(message: impl Into<String>) -> AiProviderError {
    AiProviderError::new(AiProviderErrorCode::InvalidProvider, message)
}

fn not_found(id: &str) -> AiProviderError {
    AiProviderError::new(
        AiProviderErrorCode::NotFound,
        format!("AI provider was not found: {id}"),
    )
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::{
        AiProvider, AiProviderError, AiProviderErrorCode, AiProviderService, AiProviderStorePort,
        AiProviderType,
    };

    #[derive(Debug, Default)]
    struct MemoryStore {
        providers: Mutex<Vec<AiProvider>>,
    }

    impl AiProviderStorePort for MemoryStore {
        fn load(&self) -> Result<Vec<AiProvider>, AiProviderError> {
            Ok(self
                .providers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone())
        }

        fn save(&self, providers: &[AiProvider]) -> Result<(), AiProviderError> {
            providers.clone_into(
                &mut self
                    .providers
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
            Ok(())
        }
    }

    fn provider(id: &str, is_default: bool) -> AiProvider {
        AiProvider {
            id: id.to_owned(),
            name: format!("Provider {id}"),
            provider_type: AiProviderType::OpenAiCompatible,
            api_key: "secret".to_owned(),
            base_url: "https://example.invalid/v1".to_owned(),
            model: "model-1".to_owned(),
            is_default,
        }
    }

    #[test]
    fn provider_input_deserializes_camel_case_fields() {
        let value: AiProvider = serde_json::from_str(
            r#"{
                "id":"provider-1",
                "name":"Provider provider-1",
                "providerType":"open_ai_compatible",
                "apiKey":"secret",
                "baseUrl":"https://example.invalid/v1",
                "model":"model-1",
                "isDefault":true
            }"#,
        )
        .expect("deserialize provider input");

        assert_eq!(value, provider("provider-1", true));
    }

    #[test]
    fn crud_keeps_exactly_one_default_provider() {
        let store = Arc::new(MemoryStore::default());
        let service = AiProviderService::new(store);

        let first = service
            .add(provider("first", false))
            .expect("add first provider");
        assert!(first.is_default);
        service
            .add(provider("second", false))
            .expect("add second provider");
        let selected = service
            .set_default("second")
            .expect("set second as default");
        assert!(selected.is_default);

        let mut second = selected;
        second.name = "Updated".to_owned();
        second.api_key.clear();
        second.is_default = false;
        let updated = service.update(second).expect("update provider");
        assert!(updated.is_default, "update must preserve the default");
        assert_eq!(updated.name, "Updated");
        assert_eq!(updated.api_key, "secret", "blank update keeps stored key");

        service.remove("second").expect("remove default provider");
        let remaining = service.list().expect("list providers");
        assert_eq!(remaining.len(), 1);
        assert!(remaining[0].is_default);
        assert_eq!(remaining[0].id, "first");
    }

    #[test]
    fn duplicate_and_missing_ids_return_stable_errors() {
        let service = AiProviderService::new(Arc::new(MemoryStore::default()));
        service.add(provider("same", false)).expect("add provider");

        let duplicate = service
            .add(provider("same", false))
            .expect_err("duplicate id must fail");
        assert_eq!(duplicate.code(), AiProviderErrorCode::DuplicateId);
        let missing = service
            .set_default("missing")
            .expect_err("missing id must fail");
        assert_eq!(missing.stable_code(), "AI_PROVIDER_NOT_FOUND");
    }
}
