use std::{
    fmt::{self, Display, Formatter},
    sync::Arc,
};

use serde::Deserialize;

use crate::{
    AiError, AiProvider, PromptWriterPort, translation_prompt::PROMPT_WRITER_SYSTEM_PROMPT,
};

const PROMPT_MAX_CHARS: usize = 2_000;
const LYRICS_MAX_CHARS: usize = 12_000;
const PROMPT_WRITER_TEST_BRIEF: &str =
    "Write a concise instrumental calm piano underscore prompt. Return no vocals.";

/// Text-only result emitted by a configured Prompt Writer.
///
/// It deliberately contains no local execution control, quality state, route, model, worker, or
/// artifact information.  The Batch 2 entry facade combines this text with the already validated
/// local v2 request only after ModelPack and route admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptWriterText {
    prompt: String,
    lyrics: Option<String>,
}

impl PromptWriterText {
    #[must_use]
    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    #[must_use]
    pub fn lyrics(&self) -> Option<&str> {
        self.lyrics.as_deref()
    }
}

/// Application service for the Prompt Writer's deliberately narrow text boundary.
#[derive(Clone)]
pub struct ExpertGenerationService {
    prompt_writer: Arc<dyn PromptWriterPort>,
}

impl fmt::Debug for ExpertGenerationService {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExpertGenerationService")
            .finish_non_exhaustive()
    }
}

impl ExpertGenerationService {
    #[must_use]
    pub fn new(prompt_writer: Arc<dyn PromptWriterPort>) -> Self {
        Self { prompt_writer }
    }

    /// Requests a remote text draft.  This method never admits a ModelPack, creates a job, or
    /// calls a generation dispatcher; those responsibilities belong exclusively to the Batch 2
    /// music entry facade.
    pub fn write_prompt_text(
        &self,
        user_text: &str,
        provider: &AiProvider,
    ) -> Result<PromptWriterText, ExpertGenerationError> {
        let user_text = user_text.trim();
        if user_text.is_empty() {
            return Err(ExpertGenerationError::InvalidInput(
                "music description must not be empty".to_owned(),
            ));
        }
        if user_text.chars().count() > PROMPT_MAX_CHARS {
            return Err(ExpertGenerationError::InvalidInput(format!(
                "music description must contain at most {PROMPT_MAX_CHARS} characters"
            )));
        }
        let raw = self
            .prompt_writer
            .write_prompt(provider, PROMPT_WRITER_SYSTEM_PROMPT, user_text)
            .map_err(ExpertGenerationError::AiRequest)?;
        parse_prompt_writer_text(&raw)
    }

    /// Verifies the selected Prompt Writer without ModelPack admission or audio queueing.
    pub fn test_prompt_writer(&self, provider: &AiProvider) -> Result<(), ExpertGenerationError> {
        self.write_prompt_text(PROMPT_WRITER_TEST_BRIEF, provider)
            .map(|_| ())
    }
}

/// Stable failures exposed by the expert-mode text use case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpertGenerationError {
    ProviderNotConfigured,
    ProviderNotFound(String),
    InvalidInput(String),
    AiRequest(AiError),
    InvalidJson(String),
    InvalidOutput(String),
}

impl ExpertGenerationError {
    #[must_use]
    pub const fn stable_code(&self) -> &'static str {
        match self {
            Self::ProviderNotConfigured => "AI_PROVIDER_NOT_CONFIGURED",
            Self::ProviderNotFound(_) => "AI_PROVIDER_NOT_FOUND",
            Self::InvalidInput(_) => "AI_TRANSLATION_INPUT_INVALID",
            Self::AiRequest(error) => error.stable_code(),
            Self::InvalidJson(_) => "AI_TRANSLATION_JSON_INVALID",
            Self::InvalidOutput(_) => "AI_TRANSLATION_OUTPUT_INVALID",
        }
    }
}

impl Display for ExpertGenerationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProviderNotConfigured => {
                formatter.write_str("Prompt Writer provider is not configured")
            }
            Self::ProviderNotFound(id) => {
                write!(formatter, "Prompt Writer provider was not found: {id}")
            }
            Self::InvalidInput(message)
            | Self::InvalidJson(message)
            | Self::InvalidOutput(message) => formatter.write_str(message),
            Self::AiRequest(error) => write!(formatter, "Prompt writing request failed: {error}"),
        }
    }
}

impl std::error::Error for ExpertGenerationError {}

/// Selects an explicit provider or the configured default.
pub fn select_ai_provider(
    providers: &[AiProvider],
    provider_id: Option<&str>,
) -> Result<AiProvider, ExpertGenerationError> {
    if providers.is_empty() {
        return Err(ExpertGenerationError::ProviderNotConfigured);
    }
    let requested_id = provider_id.map(str::trim).filter(|id| !id.is_empty());
    if let Some(id) = requested_id {
        return providers
            .iter()
            .find(|provider| provider.id == id)
            .cloned()
            .ok_or_else(|| ExpertGenerationError::ProviderNotFound(id.to_owned()));
    }

    providers
        .iter()
        .find(|provider| provider.is_default)
        .cloned()
        .ok_or(ExpertGenerationError::ProviderNotConfigured)
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PromptDraft {
    prompt: String,
    #[serde(default)]
    lyrics: Option<String>,
}

fn parse_prompt_writer_text(raw: &str) -> Result<PromptWriterText, ExpertGenerationError> {
    let json = extract_json_object(raw)?;
    let draft: PromptDraft = serde_json::from_str(json).map_err(|error| {
        ExpertGenerationError::InvalidJson(format!(
            "Prompt Writer did not return the required text-only JSON object: {error}"
        ))
    })?;
    let prompt = draft.prompt.trim().to_owned();
    if prompt.is_empty() || prompt.chars().count() > PROMPT_MAX_CHARS {
        return Err(ExpertGenerationError::InvalidOutput(format!(
            "Prompt Writer prompt must contain 1..={PROMPT_MAX_CHARS} characters"
        )));
    }
    let lyrics = draft.lyrics.as_deref().unwrap_or_default().trim();
    if lyrics.chars().count() > LYRICS_MAX_CHARS {
        return Err(ExpertGenerationError::InvalidOutput(format!(
            "Prompt Writer lyrics must contain at most {LYRICS_MAX_CHARS} characters"
        )));
    }
    Ok(PromptWriterText {
        prompt,
        lyrics: (!lyrics.is_empty()).then(|| lyrics.to_owned()),
    })
}

fn extract_json_object(raw: &str) -> Result<&str, ExpertGenerationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ExpertGenerationError::InvalidJson(
            "Prompt Writer returned an empty response".to_owned(),
        ));
    }
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Ok(trimmed);
    }

    let start = trimmed.find('{').ok_or_else(|| {
        ExpertGenerationError::InvalidJson(
            "Prompt Writer response contains no JSON object".to_owned(),
        )
    })?;
    let end = trimmed.rfind('}').ok_or_else(|| {
        ExpertGenerationError::InvalidJson(
            "Prompt Writer response contains an incomplete JSON object".to_owned(),
        )
    })?;
    if end < start {
        return Err(ExpertGenerationError::InvalidJson(
            "Prompt Writer response contains an incomplete JSON object".to_owned(),
        ));
    }
    Ok(&trimmed[start..=end])
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::{ExpertGenerationService, select_ai_provider};
    use crate::{
        AiError, AiProvider, AiProviderType, PROMPT_WRITER_SYSTEM_PROMPT, PromptWriterPort,
    };

    #[derive(Debug)]
    struct MockPromptWriter {
        response: Result<String, AiError>,
        calls: Mutex<Vec<(String, String)>>,
    }

    impl MockPromptWriter {
        fn returning(response: &str) -> Self {
            Self {
                response: Ok(response.to_owned()),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn failing(error: AiError) -> Self {
            Self {
                response: Err(error),
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl PromptWriterPort for MockPromptWriter {
        fn write_prompt(
            &self,
            _provider: &AiProvider,
            system: &str,
            user: &str,
        ) -> Result<String, AiError> {
            self.calls
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((system.to_owned(), user.to_owned()));
            self.response.clone()
        }
    }

    fn provider(id: &str, is_default: bool) -> AiProvider {
        AiProvider {
            id: id.to_owned(),
            name: format!("Provider {id}"),
            provider_type: AiProviderType::OpenAiCompatible,
            api_key: "test-key".to_owned(),
            base_url: "https://example.invalid/v1".to_owned(),
            model: "test-model".to_owned(),
            is_default,
        }
    }

    #[test]
    fn prompt_writer_returns_only_text_without_generation_dependencies() {
        let writer = Arc::new(MockPromptWriter::returning(
            r#"{"prompt":"warm pop ballad, broad arc","lyrics":"[Verse] hello"}"#,
        ));
        let service = ExpertGenerationService::new(writer.clone());

        let text = service
            .write_prompt_text("warm pop ballad", &provider("default", true))
            .expect("text draft");

        assert_eq!(text.prompt(), "warm pop ballad, broad arc");
        assert_eq!(text.lyrics(), Some("[Verse] hello"));
        let calls = writer
            .calls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, PROMPT_WRITER_SYSTEM_PROMPT);
    }

    #[test]
    fn nullable_writer_lyrics_are_normalized_to_none_for_execution_stage_validation() {
        let service = ExpertGenerationService::new(Arc::new(MockPromptWriter::returning(
            r#"{"prompt":"clear vocal hook","lyrics":null}"#,
        )));

        let text = service
            .write_prompt_text("make a vocal hook", &provider("default", true))
            .expect("lyrics=null remains a text-only result for the entry facade");

        assert_eq!(text.prompt(), "clear vocal hook");
        assert_eq!(text.lyrics(), None);
    }

    #[test]
    fn remote_execution_controls_are_rejected_as_text_contract_violations() {
        let service = ExpertGenerationService::new(Arc::new(MockPromptWriter::returning(
            r#"{"prompt":"safe","steps":64}"#,
        )));
        let error = service
            .write_prompt_text("safe", &provider("default", true))
            .expect_err("remote controls must fail closed");
        assert_eq!(error.stable_code(), "AI_TRANSLATION_JSON_INVALID");
    }

    #[test]
    fn fenced_text_json_is_accepted_without_interpreting_execution_parameters() {
        let writer = Arc::new(MockPromptWriter::returning(
            "Here is the draft:\n```json\n{\"prompt\":\"clear vocal hook\",\"lyrics\":\"[Chorus] stay\"}\n```",
        ));
        let text = ExpertGenerationService::new(writer.clone())
            .write_prompt_text("make a hook", &provider("default", true))
            .expect("fenced text-only JSON");

        assert_eq!(text.prompt(), "clear vocal hook");
        assert_eq!(text.lyrics(), Some("[Chorus] stay"));
        assert_eq!(
            writer
                .calls
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len(),
            1
        );
    }

    #[test]
    fn malformed_text_json_returns_stable_error_after_exactly_one_writer_attempt() {
        let writer = Arc::new(MockPromptWriter::returning("{not JSON}"));
        let error = ExpertGenerationService::new(writer.clone())
            .write_prompt_text("safe local draft", &provider("default", true))
            .expect_err("malformed provider text must not become a generation request");

        assert_eq!(error.stable_code(), "AI_TRANSLATION_JSON_INVALID");
        assert_eq!(
            writer
                .calls
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len(),
            1
        );
    }

    #[test]
    fn provider_transport_failure_preserves_the_stable_network_error() {
        let writer = Arc::new(MockPromptWriter::failing(AiError::Transport(
            "offline test transport".to_owned(),
        )));
        let error = ExpertGenerationService::new(writer)
            .write_prompt_text("safe local draft", &provider("default", true))
            .expect_err("provider error");

        assert_eq!(error.stable_code(), "AI_PROVIDER_REQUEST_FAILED");
    }

    #[test]
    fn remote_duration_and_worker_controls_cannot_enter_the_text_contract() {
        let service = ExpertGenerationService::new(Arc::new(MockPromptWriter::returning(
            r#"{"prompt":"safe","durationFrames":480000,"worker":"gpu-0"}"#,
        )));
        let error = service
            .write_prompt_text("safe", &provider("default", true))
            .expect_err("all remote execution controls must fail closed");

        assert_eq!(error.stable_code(), "AI_TRANSLATION_JSON_INVALID");
    }

    #[test]
    fn prompt_writer_test_requires_no_modelpack_or_queue() {
        let writer = Arc::new(MockPromptWriter::returning(
            r#"{"prompt":"calm piano","lyrics":""}"#,
        ));
        let service = ExpertGenerationService::new(writer.clone());
        service
            .test_prompt_writer(&provider("default", true))
            .expect("test text provider");
        assert_eq!(
            writer
                .calls
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .len(),
            1
        );
    }

    #[test]
    fn provider_selection_uses_explicit_id_or_default() {
        let providers = [provider("first", true), provider("second", false)];
        assert_eq!(
            select_ai_provider(&providers, None).expect("default").id,
            "first"
        );
        assert_eq!(
            select_ai_provider(&providers, Some("second"))
                .expect("explicit")
                .id,
            "second"
        );
        assert_eq!(
            select_ai_provider(&[], None)
                .expect_err("missing provider")
                .stable_code(),
            "AI_PROVIDER_NOT_CONFIGURED"
        );
    }
}
