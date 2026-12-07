use crate::ai::{build_client, extract_error_message, friendly_network_error, AIError, ProviderKind};
use base64::Engine;
use reqwest::Client;
use serde_json::{json, Value};

pub fn language_to_iso(language: &str) -> Option<&'static str> {
    match language.trim().to_lowercase().as_str() {
        "english" => Some("en"),
        "portuguese" | "português" => Some("pt"),
        "spanish" | "español" => Some("es"),
        _ => None, // Auto-detect
    }
}

pub async fn transcribe_wav_audio(
    provider: ProviderKind,
    model: &str,
    api_key: Option<&str>,
    wav_bytes: &[u8],
    language: &str,
) -> Result<String, AIError> {
    if wav_bytes.len() <= 44 {
        return Ok(String::new());
    }

    let cleaned_key = api_key.map(str::trim).filter(|k| !k.is_empty());
    let client = build_client()?;

    let raw_text = match provider {
        ProviderKind::Gemini => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            transcribe_with_gemini(&client, model, key, wav_bytes, language).await?
        }
        ProviderKind::Openai => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            transcribe_with_whisper_endpoint(
                &client,
                "https://api.openai.com/v1/audio/transcriptions",
                "whisper-1",
                key,
                wav_bytes,
                language_to_iso(language),
            )
            .await?
        }
        ProviderKind::Groq => {
            let key = cleaned_key.ok_or(AIError::MissingApiKey)?;
            transcribe_with_whisper_endpoint(
                &client,
                "https://api.groq.com/openai/v1/audio/transcriptions",
                "whisper-large-v3-turbo",
                key,
                wav_bytes,
                language_to_iso(language),
            )
            .await?
        }
        ProviderKind::Anthropic | ProviderKind::OpenaiCompatible => {
            return Err(AIError::UnsupportedAudio);
        }
    };

    Ok(clean_transcript(&raw_text))
}

async fn transcribe_with_gemini(
    client: &Client,
    model: &str,
    api_key: &str,
    wav_bytes: &[u8],
    language: &str,
) -> Result<String, AIError> {
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
        model.trim()
    );

    let b64 = base64::engine::general_purpose::STANDARD.encode(wav_bytes);
    let lang_hint = if language.eq_ignore_ascii_case("auto") || language.trim().is_empty() {
        "in its original spoken language".to_string()
    } else {
        format!("(likely spoken in {language}, preserve original words accurately)")
    };

    let instruction = format!(
        "Transcribe the spoken speech in this audio clip accurately {lang_hint}. \
         Return ONLY the verbatim spoken text with proper punctuation. \
         If the clip contains only silence, background noise, breathing, or unintelligible sound, return literally: EMPTY"
    );

    let body = json!({
        "contents": [{
            "role": "user",
            "parts": [
                { "text": instruction },
                {
                    "inlineData": {
                        "mimeType": "audio/wav",
                        "data": b64
                    }
                }
            ]
        }],
        "generationConfig": {
            "maxOutputTokens": 400,
            "temperature": 0.0
        }
    });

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
        return Err(AIError::ApiError {
            status: status.as_u16(),
            message: extract_error_message(&raw),
        });
    }

    let text = raw
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)
        .unwrap_or("");

    Ok(text.to_string())
}

/// Builds a lightweight RFC-2046 multipart/form-data payload for OpenAI/Groq Whisper endpoints
/// without pulling additional crates.
fn build_whisper_multipart_body(
    boundary: &str,
    whisper_model: &str,
    wav_bytes: &[u8],
    language_iso: Option<&str>,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav_bytes.len() + 512);

    // model field
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"model\"\r\n\r\n");
    body.extend_from_slice(whisper_model.as_bytes());
    body.extend_from_slice(b"\r\n");

    // optional language field
    if let Some(lang) = language_iso {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(b"Content-Disposition: form-data; name=\"language\"\r\n\r\n");
        body.extend_from_slice(lang.as_bytes());
        body.extend_from_slice(b"\r\n");
    }

    // wav file part
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        b"Content-Disposition: form-data; name=\"file\"; filename=\"segment.wav\"\r\n",
    );
    body.extend_from_slice(b"Content-Type: audio/wav\r\n\r\n");
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(b"\r\n");

    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

async fn transcribe_with_whisper_endpoint(
    client: &Client,
    endpoint: &str,
    whisper_model: &str,
    api_key: &str,
    wav_bytes: &[u8],
    language_iso: Option<&str>,
) -> Result<String, AIError> {
    let boundary = "----InterviewHelperBoundary7MA4YWxkTrZu0gW";
    let body = build_whisper_multipart_body(boundary, whisper_model, wav_bytes, language_iso);

    let resp = client
        .post(endpoint)
        .bearer_auth(api_key)
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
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

    let text = raw
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("");
    Ok(text.to_string())
}

pub fn clean_transcript(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim();
    let lower = trimmed.to_lowercase();
    let empty_markers = [
        "",
        "empty",
        "[silence]",
        "(silence)",
        "[no speech]",
        "(no speech)",
        "[inaudible]",
        "...",
        "thank you.",
    ];
    if empty_markers.contains(&lower.as_str()) {
        return String::new();
    }
    trimmed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_empty_and_silence_markers() {
        assert_eq!(clean_transcript("EMPTY"), "");
        assert_eq!(clean_transcript("  [silence]  "), "");
        assert_eq!(
            clean_transcript("Tell me about a difficult bug you solved."),
            "Tell me about a difficult bug you solved."
        );
    }

    #[test]
    fn builds_multipart_body_with_wav_and_model() {
        let body = build_whisper_multipart_body("BOUND", "whisper-1", b"RIFFDATA", Some("pt"));
        let as_str = String::from_utf8_lossy(&body);
        assert!(as_str.contains("name=\"model\"\r\n\r\nwhisper-1"));
        assert!(as_str.contains("name=\"language\"\r\n\r\npt"));
        assert!(as_str.contains("filename=\"segment.wav\""));
        assert!(as_str.contains("RIFFDATA"));
    }
}
