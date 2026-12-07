use crate::ai::audio::{clean_transcript, language_to_iso};
use crate::storage::app_data_dir;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperModelStatus {
    pub id: String,
    pub name: String,
    pub size_label: String,
    pub description: String,
    pub recommended: bool,
    pub downloaded: bool,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhisperDownloadProgress {
    pub model_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub status: String, // "downloading" | "done" | "error"
}

struct ModelCatalogEntry {
    id: &'static str,
    name: &'static str,
    filename: &'static str,
    size_label: &'static str,
    description: &'static str,
    recommended: bool,
    url: &'static str,
}

const WHISPER_CATALOG: &[ModelCatalogEntry] = &[
    ModelCatalogEntry {
        id: "tiny",
        name: "Whisper Tiny",
        filename: "ggml-tiny.bin",
        size_label: "~75 MB",
        description: "Fastest & lightest — ideal for older laptops or low RAM.",
        recommended: false,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    },
    ModelCatalogEntry {
        id: "base",
        name: "Whisper Base",
        filename: "ggml-base.bin",
        size_label: "~148 MB",
        description: "Recommended — great balance of speed and multilingual accuracy (EN/PT/ES).",
        recommended: true,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
    },
    ModelCatalogEntry {
        id: "small",
        name: "Whisper Small",
        filename: "ggml-small.bin",
        size_label: "~488 MB",
        description: "Higher accuracy for technical terminology and accents (uses more CPU).",
        recommended: false,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
    },
];

static CACHED_CONTEXT: OnceLock<Mutex<Option<(String, WhisperContext)>>> = OnceLock::new();

fn context_cache() -> &'static Mutex<Option<(String, WhisperContext)>> {
    CACHED_CONTEXT.get_or_init(|| Mutex::new(None))
}

fn find_catalog_entry(model_id: &str) -> Result<&'static ModelCatalogEntry, String> {
    WHISPER_CATALOG
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Unknown Whisper model '{model_id}'."))
}

pub fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app_data_dir(app)?.join("models");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create models directory: {e}"))?;
    Ok(dir)
}

pub fn model_file_path(app: &AppHandle, model_id: &str) -> Result<PathBuf, String> {
    let entry = find_catalog_entry(model_id)?;
    Ok(models_dir(app)?.join(entry.filename))
}

pub fn list_whisper_models(app: &AppHandle) -> Result<Vec<WhisperModelStatus>, String> {
    let dir = models_dir(app)?;
    let mut out = Vec::with_capacity(WHISPER_CATALOG.len());

    for entry in WHISPER_CATALOG {
        let path = dir.join(entry.filename);
        let meta = fs::metadata(&path).ok();
        let downloaded = meta.as_ref().map(|m| m.len() > 1_000_000).unwrap_or(false);
        let size_bytes = if downloaded {
            meta.map(|m| m.len())
        } else {
            None
        };

        out.push(WhisperModelStatus {
            id: entry.id.to_string(),
            name: entry.name.to_string(),
            size_label: entry.size_label.to_string(),
            description: entry.description.to_string(),
            recommended: entry.recommended,
            downloaded,
            size_bytes,
        });
    }

    Ok(out)
}

pub async fn download_whisper_model(app: AppHandle, model_id: String) -> Result<Vec<WhisperModelStatus>, String> {
    let entry = find_catalog_entry(&model_id)?;
    let dest = models_dir(&app)?.join(entry.filename);
    let part = models_dir(&app)?.join(format!("{}.part", entry.filename));

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .user_agent("InterviewHelper/0.1.0")
        .build()
        .map_err(|e| format!("Failed to initialize download client: {e}"))?;

    let resp = client
        .get(entry.url)
        .send()
        .await
        .map_err(|e| format!("Failed to connect to Hugging Face to download model: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Model download failed with HTTP status {}.",
            resp.status()
        ));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut file = fs::File::create(&part)
        .map_err(|e| format!("Failed to create temporary model file: {e}"))?;

    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = Instant::now();
    let mut stream = resp.bytes_stream();

    let _ = app.emit(
        "whisper-download-progress",
        WhisperDownloadProgress {
            model_id: model_id.clone(),
            downloaded_bytes: 0,
            total_bytes,
            percent: 0,
            status: "downloading".into(),
        },
    );

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                let _ = fs::remove_file(&part);
                let _ = app.emit(
                    "whisper-download-progress",
                    WhisperDownloadProgress {
                        model_id: model_id.clone(),
                        downloaded_bytes,
                        total_bytes,
                        percent: 0,
                        status: "error".into(),
                    },
                );
                return Err(format!("Download interrupted: {e}"));
            }
        };

        file.write_all(&chunk)
            .map_err(|e| format!("Failed writing model data to disk: {e}"))?;
        downloaded_bytes += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(150) {
            let percent = if total_bytes > 0 {
                ((downloaded_bytes.saturating_mul(100)) / total_bytes).min(99) as u8
            } else {
                0
            };
            let _ = app.emit(
                "whisper-download-progress",
                WhisperDownloadProgress {
                    model_id: model_id.clone(),
                    downloaded_bytes,
                    total_bytes,
                    percent,
                    status: "downloading".into(),
                },
            );
            last_emit = Instant::now();
        }
    }

    file.flush()
        .map_err(|e| format!("Failed flushing model file: {e}"))?;
    drop(file);

    fs::rename(&part, &dest)
        .map_err(|e| format!("Failed finalizing downloaded model file: {e}"))?;

    let _ = app.emit(
        "whisper-download-progress",
        WhisperDownloadProgress {
            model_id,
            downloaded_bytes,
            total_bytes: total_bytes.max(downloaded_bytes),
            percent: 100,
            status: "done".into(),
        },
    );

    list_whisper_models(&app)
}

pub fn delete_whisper_model(app: &AppHandle, model_id: &str) -> Result<Vec<WhisperModelStatus>, String> {
    let path = model_file_path(app, model_id)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Failed to delete model file: {e}"))?;
    }
    if let Ok(mut guard) = context_cache().lock() {
        if guard.as_ref().map(|(id, _)| id.as_str()) == Some(model_id) {
            *guard = None;
        }
    }
    list_whisper_models(app)
}

pub fn transcribe_samples_local(
    app: &AppHandle,
    model_id: &str,
    samples: &[i16],
    language: &str,
) -> Result<String, String> {
    if samples.is_empty() {
        return Ok(String::new());
    }

    let path = model_file_path(app, model_id)?;
    if !path.exists() {
        return Err(format!(
            "Local Whisper model '{model_id}' is not downloaded yet. Open Step 1 (AI Setup) → Local Whisper to download it."
        ));
    }

    let path_str = path
        .to_str()
        .ok_or_else(|| "Model path contains invalid UTF-8.".to_string())?;

    let mut cache = context_cache()
        .lock()
        .map_err(|_| "Failed to lock Whisper context cache.".to_string())?;

    let needs_load = cache
        .as_ref()
        .map(|(loaded_id, _)| loaded_id != model_id)
        .unwrap_or(true);

    if needs_load {
        let ctx = WhisperContext::new_with_params(path_str, WhisperContextParameters::default())
            .map_err(|e| format!("Failed to load Local Whisper model '{model_id}': {e}"))?;
        *cache = Some((model_id.to_string(), ctx));
    }

    let (_, ctx) = cache
        .as_ref()
        .ok_or_else(|| "Whisper context unavailable.".to_string())?;

    let mut state = ctx
        .create_state()
        .map_err(|e| format!("Failed to create Whisper inference state: {e}"))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 6) as i32)
        .unwrap_or(4);
    params.set_n_threads(threads);
    params.set_language(language_to_iso(language));
    params.set_translate(false);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    let pcm_f32: Vec<f32> = samples.iter().map(|&s| s as f32 / 32768.0).collect();

    state
        .full(params, &pcm_f32)
        .map_err(|e| format!("Local Whisper transcription failed: {e}"))?;

    let num_segments = state
        .full_n_segments()
        .map_err(|e| format!("Failed reading Whisper segments: {e}"))?;

    let mut full_text = String::new();
    for i in 0..num_segments {
        if let Ok(seg) = state.full_get_segment_text(i) {
            if !full_text.is_empty() {
                full_text.push(' ');
            }
            full_text.push_str(seg.trim());
        }
    }

    Ok(clean_transcript(&full_text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whisper_catalog_has_recommended_base_model() {
        assert_eq!(WHISPER_CATALOG.len(), 3);
        assert!(WHISPER_CATALOG.iter().any(|m| m.id == "base" && m.recommended));
    }
}
