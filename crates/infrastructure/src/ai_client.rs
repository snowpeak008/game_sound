use std::{io::Read, net::IpAddr, time::Duration};

use reqwest::blocking::{Client, Request};
use serde::Deserialize;
use serde_json::json;
pub use timbre_application::{AiError, PromptWriterPort};
use timbre_application::{AiProvider, AiProviderType};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_PROMPT_RESPONSE_BYTES: usize = 64 * 1024;
const ANTHROPIC_VERSION: &str = "2023-06-01";
const ANTHROPIC_MAX_TOKENS: u32 = 4_096;

/// HTTP chat adapter backed by reqwest and rustls.
#[derive(Debug, Clone)]
pub struct ReqwestPromptWriter {
    client: Client,
}

impl ReqwestPromptWriter {
    pub fn new() -> Result<Self, AiError> {
        Client::builder()
            .timeout(DEFAULT_TIMEOUT)
            .build()
            .map(|client| Self { client })
            .map_err(|error| AiError::Transport(format!("build AI HTTP client: {error}")))
    }

    fn build_request(
        &self,
        provider: &AiProvider,
        system: &str,
        user: &str,
    ) -> Result<Request, AiError> {
        validate_configuration(provider)?;
        let base_url = validated_base_url(provider)?;
        let request = match provider.provider_type {
            AiProviderType::OpenAiCompatible => {
                let mut request = self
                    .client
                    .post(format!("{base_url}/chat/completions"))
                    .json(&json!({
                        "model": provider.model,
                        "messages": [
                            {"role": "system", "content": system},
                            {"role": "user", "content": user}
                        ]
                    }));
                if !provider.api_key.is_empty() {
                    request = request.bearer_auth(&provider.api_key);
                }
                request
            }
            AiProviderType::Anthropic => self
                .client
                .post(format!("{base_url}/v1/messages"))
                .header("x-api-key", &provider.api_key)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .json(&json!({
                    "model": provider.model,
                    "max_tokens": ANTHROPIC_MAX_TOKENS,
                    "system": system,
                    "messages": [{"role": "user", "content": user}]
                })),
        };
        request
            .build()
            .map_err(|error| AiError::Configuration(format!("build AI request: {error}")))
    }
}

impl PromptWriterPort for ReqwestPromptWriter {
    fn write_prompt(
        &self,
        provider: &AiProvider,
        system: &str,
        user: &str,
    ) -> Result<String, AiError> {
        let request = self.build_request(provider, system, user)?;
        let mut response = self
            .client
            .execute(request)
            .map_err(|error| AiError::Transport(format!("send prompt request: {error}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(AiError::HttpStatus(status.as_u16()));
        }
        let mut bytes = Vec::new();
        response
            .by_ref()
            .take((MAX_PROMPT_RESPONSE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|error| AiError::Transport(format!("read prompt response: {error}")))?;
        if bytes.len() > MAX_PROMPT_RESPONSE_BYTES {
            return Err(AiError::InvalidResponse(format!(
                "prompt response exceeds {MAX_PROMPT_RESPONSE_BYTES} bytes"
            )));
        }
        parse_response(provider.provider_type, &bytes)
    }
}

#[derive(Debug, Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoice {
    message: OpenAiMessage,
}

#[derive(Debug, Deserialize)]
struct OpenAiMessage {
    content: String,
}

#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    content: Vec<AnthropicContentBlock>,
}

#[derive(Debug, Deserialize)]
struct AnthropicContentBlock {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

fn validate_configuration(provider: &AiProvider) -> Result<(), AiError> {
    if provider.base_url.trim().is_empty() {
        return Err(AiError::Configuration(
            "AI provider baseUrl must not be empty".to_owned(),
        ));
    }
    if provider.model.trim().is_empty() {
        return Err(AiError::Configuration(
            "AI provider model must not be empty".to_owned(),
        ));
    }
    if provider.provider_type == AiProviderType::Anthropic && provider.api_key.trim().is_empty() {
        return Err(AiError::Configuration(
            "Anthropic apiKey must not be empty".to_owned(),
        ));
    }
    Ok(())
}

fn validated_base_url(provider: &AiProvider) -> Result<String, AiError> {
    validate_configuration(provider)?;
    let raw = provider.base_url.trim_end_matches('/');
    let url = reqwest::Url::parse(raw).map_err(|error| {
        AiError::Configuration(format!("invalid prompt service baseUrl: {error}"))
    })?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AiError::Configuration(
            "prompt service baseUrl must not contain credentials".to_owned(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AiError::Configuration(
            "prompt service baseUrl must not contain a query or fragment".to_owned(),
        ));
    }
    let host = url.host_str().ok_or_else(|| {
        AiError::Configuration("prompt service baseUrl must contain a host".to_owned())
    })?;
    let secure = url.scheme() == "https";
    let local_http = url.scheme() == "http" && is_loopback_host(host);
    if !secure && !local_http {
        return Err(AiError::Configuration(
            "prompt service baseUrl must use HTTPS; HTTP is allowed only for localhost or loopback addresses"
                .to_owned(),
        ));
    }
    Ok(raw.to_owned())
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

fn parse_response(provider_type: AiProviderType, bytes: &[u8]) -> Result<String, AiError> {
    match provider_type {
        AiProviderType::OpenAiCompatible => {
            let response: OpenAiResponse = serde_json::from_slice(bytes).map_err(|error| {
                AiError::InvalidResponse(format!("parse OpenAI-compatible response: {error}"))
            })?;
            response
                .choices
                .into_iter()
                .next()
                .map(|choice| choice.message.content)
                .filter(|content| !content.is_empty())
                .ok_or_else(|| {
                    AiError::InvalidResponse(
                        "OpenAI-compatible response contains no message content".to_owned(),
                    )
                })
        }
        AiProviderType::Anthropic => {
            let response: AnthropicResponse = serde_json::from_slice(bytes).map_err(|error| {
                AiError::InvalidResponse(format!("parse Anthropic response: {error}"))
            })?;
            let content = response
                .content
                .into_iter()
                .filter(|block| block.kind == "text")
                .filter_map(|block| block.text)
                .collect::<String>();
            if content.is_empty() {
                Err(AiError::InvalidResponse(
                    "Anthropic response contains no text content".to_owned(),
                ))
            } else {
                Ok(content)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use reqwest::header::AUTHORIZATION;
    use serde_json::Value;
    use timbre_application::{AiProvider, AiProviderType};

    use super::{ANTHROPIC_VERSION, AiError, ReqwestPromptWriter, parse_response};

    fn provider(provider_type: AiProviderType) -> AiProvider {
        AiProvider {
            id: "provider-1".to_owned(),
            name: "Provider".to_owned(),
            provider_type,
            api_key: "test-key".to_owned(),
            base_url: "https://example.invalid/v1/".to_owned(),
            model: "model-1".to_owned(),
            is_default: true,
        }
    }

    #[test]
    fn open_ai_request_uses_bearer_auth_and_chat_completions_body() {
        let client = ReqwestPromptWriter::new().expect("HTTP client");
        let request = client
            .build_request(
                &provider(AiProviderType::OpenAiCompatible),
                "system text",
                "user text",
            )
            .expect("request");

        assert_eq!(
            request.url().as_str(),
            "https://example.invalid/v1/chat/completions"
        );
        assert_eq!(request.headers()[AUTHORIZATION], "Bearer test-key");
        let body: Value = serde_json::from_slice(
            request
                .body()
                .and_then(reqwest::blocking::Body::as_bytes)
                .expect("JSON body"),
        )
        .expect("parse JSON body");
        assert_eq!(body["model"], "model-1");
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][1]["content"], "user text");
    }

    #[test]
    fn anthropic_request_uses_native_headers_and_messages_body() {
        let client = ReqwestPromptWriter::new().expect("HTTP client");
        let mut anthropic = provider(AiProviderType::Anthropic);
        anthropic.base_url = "https://api.anthropic.invalid/".to_owned();
        let request = client
            .build_request(&anthropic, "system text", "user text")
            .expect("request");

        assert_eq!(
            request.url().as_str(),
            "https://api.anthropic.invalid/v1/messages"
        );
        assert_eq!(request.headers()["x-api-key"], "test-key");
        assert_eq!(request.headers()["anthropic-version"], ANTHROPIC_VERSION);
        assert!(!request.headers().contains_key(AUTHORIZATION));
        let body: Value = serde_json::from_slice(
            request
                .body()
                .and_then(reqwest::blocking::Body::as_bytes)
                .expect("JSON body"),
        )
        .expect("parse JSON body");
        assert_eq!(body["model"], "model-1");
        assert_eq!(body["system"], "system text");
        assert_eq!(body["messages"][0]["role"], "user");
    }

    #[test]
    fn response_parsers_extract_text_without_sending_requests() {
        let open_ai = parse_response(
            AiProviderType::OpenAiCompatible,
            br#"{"choices":[{"message":{"content":"open ai text"}}]}"#,
        )
        .expect("OpenAI response");
        let anthropic = parse_response(
            AiProviderType::Anthropic,
            br#"{"content":[{"type":"text","text":"part one"},{"type":"tool_use"},{"type":"text","text":" part two"}]}"#,
        )
        .expect("Anthropic response");

        assert_eq!(open_ai, "open ai text");
        assert_eq!(anthropic, "part one part two");
    }

    #[test]
    fn missing_base_url_fails_before_network_io() {
        let client = ReqwestPromptWriter::new().expect("HTTP client");
        let mut configured = provider(AiProviderType::OpenAiCompatible);
        configured.base_url.clear();

        let error = client
            .build_request(&configured, "system", "user")
            .expect_err("missing URL must fail");
        assert!(matches!(error, AiError::Configuration(_)));
        assert_eq!(error.stable_code(), "AI_PROVIDER_CONFIGURATION_INVALID");
    }

    #[test]
    fn remote_plain_http_is_rejected_but_loopback_http_is_allowed() {
        let client = ReqwestPromptWriter::new().expect("HTTP client");
        let mut remote = provider(AiProviderType::OpenAiCompatible);
        remote.base_url = "http://prompt.example.invalid/v1".to_owned();
        let error = client
            .build_request(&remote, "system", "user")
            .expect_err("remote plaintext HTTP must fail");
        assert!(matches!(error, AiError::Configuration(_)));

        remote.base_url = "http://127.0.0.1:8000/v1".to_owned();
        assert!(client.build_request(&remote, "system", "user").is_ok());
    }
}
