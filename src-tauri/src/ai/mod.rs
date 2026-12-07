pub mod audio;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Gemini,
    Openai,
    Groq,
    Anthropic,
    OpenaiCompatible,
}

impl ProviderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderKind::Gemini => "gemini",
            ProviderKind::Openai => "openai",
            ProviderKind::Groq => "groq",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::OpenaiCompatible => "openai_compatible",
        }
    }

    pub fn all() -> [ProviderKind; 5] {
        [
            ProviderKind::Gemini,
            ProviderKind::Openai,
            ProviderKind::Groq,
            ProviderKind::Anthropic,
            ProviderKind::OpenaiCompatible,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioSupport {
    NativeAudio,
    SameKeyTranscription,
    TextOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMetadata {
    pub id: ProviderKind,
    pub name: String,
    pub tagline: String,
    pub audio_support: AudioSupport,
    pub audio_note: String,
    pub requires_api_key: bool,
    pub supports_custom_base_url: bool,
    pub default_base_url: Option<String>,
    pub default_model: String,
    pub recommended_models: Vec<String>,
    pub key_url: Option<String>,
    pub key_instructions: String,
}

pub fn provider_catalog() -> Vec<ProviderMetadata> {
    vec![
        ProviderMetadata {
            id: ProviderKind::Gemini,
            name: "Google Gemini".into(),
            tagline: "Best all-in-one option with a generous free tier".into(),
            audio_support: AudioSupport::NativeAudio,
            audio_note: "Native audio + text with 1 single API key (no extra transcription tool needed)".into(),
            requires_api_key: true,
            supports_custom_base_url: false,
            default_base_url: None,
            default_model: "gemini-3.5-flash-lite".into(),
            recommended_models: vec![
                "gemini-3.5-flash-lite".into(),
                "gemini-3.5-flash".into(),
                "gemini-3.1-flash-lite".into(),
            ],
            key_url: Some("https://aistudio.google.com/apikey".into()),
            key_instructions: "Open Google AI Studio, sign in with your Google account, and click 'Create API key'. Free tier works out of the box.".into(),
        },
        ProviderMetadata {
            id: ProviderKind::Openai,
            name: "OpenAI".into(),
            tagline: "GPT models + Whisper transcription on the same account".into(),
            audio_support: AudioSupport::SameKeyTranscription,
            audio_note: "Uses your OpenAI key for both chat assistance and audio transcription".into(),
            requires_api_key: true,
            supports_custom_base_url: false,
            default_base_url: None,
            default_model: "gpt-4o-mini".into(),
            recommended_models: vec![
                "gpt-4o-mini".into(),
                "gpt-4o".into(),
                "gpt-4.1-mini".into(),
            ],
            key_url: Some("https://platform.openai.com/api-keys".into()),
            key_instructions: "Create a secret key in the OpenAI Platform dashboard (requires API billing credits).".into(),
        },
        ProviderMetadata {
            id: ProviderKind::Groq,
            name: "Groq".into(),
            tagline: "Ultra-low latency inference with fast Whisper support".into(),
            audio_support: AudioSupport::SameKeyTranscription,
            audio_note: "Uses your Groq key for ultra-fast LLM responses and Whisper transcription".into(),
            requires_api_key: true,
            supports_custom_base_url: false,
            default_base_url: None,
            default_model: "llama-3.3-70b-versatile".into(),
            recommended_models: vec![
                "llama-3.3-70b-versatile".into(),
                "llama-3.1-8b-instant".into(),
            ],
            key_url: Some("https://console.groq.com/keys".into()),
            key_instructions: "Sign in to GroqCloud Console and create a free API key.".into(),
        },
        ProviderMetadata {
            id: ProviderKind::Anthropic,
            name: "Anthropic Claude".into(),
            tagline: "Strong reasoning and nuanced interview coaching".into(),
            audio_support: AudioSupport::TextOnly,
            audio_note: "Text-only model: live audio will pair with local Whisper or a transcription key in Phase 3".into(),
            requires_api_key: true,
            supports_custom_base_url: false,
            default_base_url: None,
            default_model: "claude-sonnet-4-20250514".into(),
            recommended_models: vec![
                "claude-sonnet-4-20250514".into(),
                "claude-3-5-haiku-latest".into(),
            ],
            key_url: Some("https://console.anthropic.com/settings/keys".into()),
            key_instructions: "Generate an API key from the Anthropic Console.".into(),
        },
        ProviderMetadata {
            id: ProviderKind::OpenaiCompatible,
            name: "OpenAI-Compatible / Local".into(),
            tagline: "Ollama, LM Studio, OpenRouter, DeepSeek, or custom endpoints".into(),
            audio_support: AudioSupport::TextOnly,
            audio_note: "Connect any local or cloud OpenAI-compatible server (API key optional for local models)".into(),
            requires_api_key: false,
            supports_custom_base_url: true,
            default_base_url: Some("http://localhost:11434/v1".into()),
            default_model: "llama3.2".into(),
            recommended_models: vec![
                "llama3.2".into(),
                "qwen2.5:7b".into(),
                "deepseek-chat".into(),
                "openai/gpt-4o-mini".into(),
            ],
            key_url: Some("https://openrouter.ai/keys".into()),
            key_instructions: "For local Ollama use http://localhost:11434/v1 (no API key needed). For OpenRouter use https://openrouter.ai/api/v1 with your key.".into(),
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct CompletionRequest {
    pub system_prompt: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub max_tokens: u32,
    pub temperature: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionResponse {
    pub text: String,
    pub latency_ms: u64,
}

#[derive(Debug, Error)]
pub enum AIError {
    #[error("API key is required for this provider.")]
    MissingApiKey,
    #[error("Base URL is required for OpenAI-compatible providers.")]
    MissingBaseUrl,
    #[error("Model name cannot be empty.")]
    MissingModel,
    #[error("Network error: {0}")]
    Network(String),
    #[error("Provider returned an error ({status}): {message}")]
    ApiError { status: u16, message: String },
    #[error("Unexpected response format from provider: {0}")]
    ParseError(String),
    #[error("Your active AI provider is text-only and does not support direct audio transcription. Switch to Google Gemini, OpenAI, or Groq for live audio listening, or type questions manually below.")]
    UnsupportedAudio,
}

pub fn build_client() -> Result<Client, AIError> {
    Client::builder()
        .timeout(Duration::from_secs(90))
        .user_agent("InterviewHelper/0.1.0")
        .build()
        .map_err(|e| AIError::Network(e.to_string()))
}

pub async fn complete_text(
    provider: ProviderKind,
    model: &str,
    api_key: Option<&str>,
    base_url: Option<&str>,
    req: CompletionRequest,
) -> Result<CompletionResponse, AIError> {
    let model = model.trim();
    if model.is_empty() {
        return Err(AIError::MissingModel);
    }

    let cleaned_key = api_key.map(str::trim).filter(|k| !k.is_empty());
    let client = build_client()?;
    let started = Instant::now();

    let text = match provider {
        ProviderKind::Gemini => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            call_gemini(&client, model, key, &req).await?
        }
        ProviderKind::Openai => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            call_openai_compatible(
                &client,
                "https://api.openai.com/v1",
                model,
                Some(key),
                &req,
            )
            .await?
        }
        ProviderKind::Groq => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            call_openai_compatible(
                &client,
                "https://api.groq.com/openai/v1",
                model,
                Some(key),
                &req,
            )
            .await?
        }
        ProviderKind::Anthropic => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            call_anthropic(&client, model, key, &req).await?
        }
        ProviderKind::OpenaiCompatible => {
            let url = base_url
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .ok_or(AIError::MissingBaseUrl)?;
            call_openai_compatible(&client, url, model, cleaned_key, &req).await?
        }
    };

    Ok(CompletionResponse {
        text,
        latency_ms: started.elapsed().as_millis() as u64,
    })
}

async fn call_gemini(
    client: &Client,
    model: &str,
    api_key: &str,
    req: &CompletionRequest,
) -> Result<String, AIError> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        model
    );

    let contents: Vec<Value> = req
        .messages
        .iter()
        .map(|m| {
            let role = if m.role == "assistant" { "model" } else { "user" };
            json!({
                "role": role,
                "parts": [{ "text": m.content }]
            })
        })
        .collect();

    let mut body = json!({
        "contents": contents,
        "generationConfig": {
            "maxOutputTokens": req.max_tokens,
            "temperature": req.temperature
        }
    });

    if let Some(sys) = &req.system_prompt {
        if !sys.trim().is_empty() {
            body["systemInstruction"] = json!({
                "parts": [{ "text": sys }]
            });
        }
    }

    let resp = client
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| AIError::Network(friendly_network_error(&e)))?;

    let status = resp.status();
    let raw: Value = resp
        .json()
        .await
        .map_err(|e| AIError::ParseError(e.to_string()))?;

    if !status.is_success() {
        let msg = extract_error_message(&raw);
        return Err(AIError::ApiError {
            status: status.as_u16(),
            message: msg,
        });
    }

    let text = raw
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| AIError::ParseError("Missing candidate text in Gemini response".into()))?;

    Ok(text.trim().to_string())
}

async fn call_openai_compatible(
    client: &Client,
    base_url: &str,
    model: &str,
    api_key: Option<&str>,
    req: &CompletionRequest,
) -> Result<String, AIError> {
    let endpoint = format!("{}/chat/completions", base_url.trim_end_matches('/'));

    let mut messages: Vec<Value> = Vec::new();
    if let Some(sys) = &req.system_prompt {
        if !sys.trim().is_empty() {
            messages.push(json!({ "role": "system", "content": sys }));
        }
    }
    for m in &req.messages {
        messages.push(json!({ "role": m.role, "content": m.content }));
    }

    let body = json!({
        "model": model,
        "messages": messages,
        "max_tokens": req.max_tokens,
        "temperature": req.temperature
    });

    let mut builder = client.post(&endpoint).json(&body);
    if let Some(key) = api_key {
        builder = builder.bearer_auth(key);
    }

    let resp = builder
        .send()
        .await
        .map_err(|e| AIError::Network(friendly_network_error(&e)))?;

    let status = resp.status();
    let raw: Value = resp
        .json()
        .await
        .map_err(|e| AIError::ParseError(e.to_string()))?;

    if !status.is_success() {
        let msg = extract_error_message(&raw);
        return Err(AIError::ApiError {
            status: status.as_u16(),
            message: msg,
        });
    }

    let text = raw
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .ok_or_else(|| AIError::ParseError("Missing choices[0].message.content in response".into()))?;

    Ok(text.trim().to_string())
}

async fn call_anthropic(
    client: &Client,
    model: &str,
    api_key: &str,
    req: &CompletionRequest,
) -> Result<String, AIError> {
    let messages: Vec<Value> = req
        .messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();

    let mut body = json!({
        "model": model,
        "max_tokens": req.max_tokens,
        "temperature": req.temperature,
        "messages": messages
    });

    if let Some(sys) = &req.system_prompt {
        if !sys.trim().is_empty() {
            body["system"] = json!(sys);
        }
    }

    let resp = client
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .await
        .map_err(|e| AIError::Network(friendly_network_error(&e)))?;

    let status = resp.status();
    let raw: Value = resp
        .json()
        .await
        .map_err(|e| AIError::ParseError(e.to_string()))?;

    if !status.is_success() {
        let msg = extract_error_message(&raw);
        return Err(AIError::ApiError {
            status: status.as_u16(),
            message: msg,
        });
    }

    let text = raw
        .pointer("/content/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| AIError::ParseError("Missing content[0].text in Anthropic response".into()))?;

    Ok(text.trim().to_string())
}

pub(crate) fn extract_error_message(raw: &Value) -> String {
    raw.pointer("/error/message")
        .and_then(Value::as_str)
        .or_else(|| raw.pointer("/message").and_then(Value::as_str))
        .map(ToString::to_string)
        .unwrap_or_else(|| raw.to_string())
}

pub(crate) fn friendly_network_error(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "Request timed out. Check your internet connection or local server status.".into()
    } else if err.is_connect() {
        "Could not connect to the endpoint. Check your internet connection or verify that your local server (e.g. Ollama) is running.".into()
    } else {
        err.to_string()
    }
}

pub async fn list_models(
    provider: ProviderKind,
    api_key: Option<&str>,
    base_url: Option<&str>,
) -> Result<Vec<String>, AIError> {
    let cleaned_key = api_key.map(str::trim).filter(|k| !k.is_empty());
    let client = build_client()?;

    match provider {
        ProviderKind::Gemini => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            let resp = client
                .get("https://generativelanguage.googleapis.com/v1beta/models?pageSize=100")
                .header("x-goog-api-key", key)
                .send()
                .await
                .map_err(|e| AIError::Network(friendly_network_error(&e)))?;

            let status = resp.status();
            let raw: Value = resp
                .json()
                .await
                .map_err(|e| AIError::ParseError(e.to_string()))?;

            if !status.is_success() {
                return Err(AIError::ApiError {
                    status: status.as_u16(),
                    message: extract_error_message(&raw),
                });
            }

            let mut models: Vec<String> = raw
                .get("models")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter(|m| {
                            m.get("supportedGenerationMethods")
                                .and_then(Value::as_array)
                                .map(|methods| {
                                    methods
                                        .iter()
                                        .any(|v| v.as_str() == Some("generateContent"))
                                })
                                .unwrap_or(false)
                        })
                        .filter_map(|m| m.get("name").and_then(Value::as_str))
                        .map(|n| n.strip_prefix("models/").unwrap_or(n).to_string())
                        .filter(|id| id.contains("gemini"))
                        .collect()
                })
                .unwrap_or_default();

            models.sort();
            models.reverse();
            Ok(models)
        }
        ProviderKind::Openai => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            list_openai_compatible_models(&client, "https://api.openai.com/v1", Some(key)).await
        }
        ProviderKind::Groq => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            list_openai_compatible_models(&client, "https://api.groq.com/openai/v1", Some(key))
                .await
        }
        ProviderKind::Anthropic => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            let resp = client
                .get("https://api.anthropic.com/v1/models")
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
                .send()
                .await
                .map_err(|e| AIError::Network(friendly_network_error(&e)))?;

            let status = resp.status();
            let raw: Value = resp
                .json()
                .await
                .map_err(|e| AIError::ParseError(e.to_string()))?;

            if !status.is_success() {
                return Err(AIError::ApiError {
                    status: status.as_u16(),
                    message: extract_error_message(&raw),
                });
            }

            let models = raw
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("id").and_then(Value::as_str))
                        .map(ToString::to_string)
                        .collect()
                })
                .unwrap_or_default();

            Ok(models)
        }
        ProviderKind::OpenaiCompatible => {
            let url = base_url
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .ok_or(AIError::MissingBaseUrl)?;
            list_openai_compatible_models(&client, url, cleaned_key).await
        }
    }
}

async fn list_openai_compatible_models(
    client: &Client,
    base_url: &str,
    api_key: Option<&str>,
) -> Result<Vec<String>, AIError> {
    let endpoint = format!("{}/models", base_url.trim_end_matches('/'));
    let mut builder = client.get(&endpoint);
    if let Some(key) = api_key {
        builder = builder.bearer_auth(key);
    }

    let resp = builder
        .send()
        .await
        .map_err(|e| AIError::Network(friendly_network_error(&e)))?;

    let status = resp.status();
    let raw: Value = resp
        .json()
        .await
        .map_err(|e| AIError::ParseError(e.to_string()))?;

    if !status.is_success() {
        return Err(AIError::ApiError {
            status: status.as_u16(),
            message: extract_error_message(&raw),
        });
    }

    let mut models: Vec<String> = raw
        .get("data")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("id").and_then(Value::as_str))
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();

    models.sort();
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_all_providers() {
        let catalog = provider_catalog();
        assert_eq!(catalog.len(), 5);
        assert!(catalog.iter().any(|p| p.id == ProviderKind::Gemini));
        assert!(catalog.iter().any(|p| p.id == ProviderKind::OpenaiCompatible));
    }

    #[test]
    fn extract_nested_error_message() {
        let val = json!({ "error": { "message": "Invalid API key" } });
        assert_eq!(extract_error_message(&val), "Invalid API key");
    }
}
