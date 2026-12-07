pub mod career;
pub mod companies;

use crate::ai::{provider_catalog, ProviderKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const KEYRING_SERVICE: &str = "interview-helper";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttEngine {
    ProviderAuto,
    LocalWhisper,
    GroqWhisper,
    OpenaiWhisper,
}

impl Default for SttEngine {
    fn default() -> Self {
        SttEngine::ProviderAuto
    }
}

fn default_whisper_model() -> String {
    "base".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedProviderSettings {
    pub model: String,
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedConfig {
    pub active_provider: ProviderKind,
    pub providers: HashMap<String, SavedProviderSettings>,
    #[serde(default)]
    pub verified_providers: HashMap<String, bool>,
    #[serde(default)]
    pub stt_engine: SttEngine,
    #[serde(default = "default_whisper_model")]
    pub local_whisper_model: String,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        let mut providers = HashMap::new();
        for item in provider_catalog() {
            providers.insert(
                item.id.as_str().to_string(),
                SavedProviderSettings {
                    model: item.default_model,
                    base_url: item.default_base_url,
                },
            );
        }
        Self {
            active_provider: ProviderKind::Gemini,
            providers,
            verified_providers: HashMap::new(),
            stt_engine: SttEngine::ProviderAuto,
            local_whisper_model: default_whisper_model(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfigView {
    pub provider: ProviderKind,
    pub model: String,
    pub base_url: Option<String>,
    pub has_api_key: bool,
    pub masked_api_key: Option<String>,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AIConfigView {
    pub active_provider: ProviderKind,
    pub storage_backend: String,
    pub stt_engine: SttEngine,
    pub local_whisper_model: String,
    pub providers: HashMap<String, ProviderConfigView>,
}

pub(crate) fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data directory: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data directory: {e}"))?;
    Ok(dir)
}

fn config_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("ai_config.json"))
}

fn fallback_secrets_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("secrets.json"))
}

pub fn load_persisted_config(app: &AppHandle) -> Result<PersistedConfig, String> {
    let path = config_file_path(app)?;
    if !path.exists() {
        return Ok(PersistedConfig::default());
    }
    let content =
        fs::read_to_string(&path).map_err(|e| format!("Failed to read config file: {e}"))?;
    let mut cfg: PersistedConfig = serde_json::from_str(&content).unwrap_or_default();

    // Ensure all known providers have default entries
    for item in provider_catalog() {
        cfg.providers
            .entry(item.id.as_str().to_string())
            .or_insert(SavedProviderSettings {
                model: item.default_model,
                base_url: item.default_base_url,
            });
    }

    // Migrate deprecated unverified Gemini default so existing configs work seamlessly
    if let Some(gemini) = cfg.providers.get_mut("gemini") {
        let verified = cfg
            .verified_providers
            .get("gemini")
            .copied()
            .unwrap_or(false);
        if !verified && gemini.model == "gemini-2.5-flash" {
            gemini.model = "gemini-3.5-flash-lite".into();
        }
    }
    Ok(cfg)
}

pub fn save_persisted_config(app: &AppHandle, cfg: &PersistedConfig) -> Result<(), String> {
    let path = config_file_path(app)?;
    let content = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&path, content).map_err(|e| format!("Failed to write config file: {e}"))?;
    Ok(())
}

fn keyring_entry(provider: ProviderKind) -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(KEYRING_SERVICE, &format!("api_key_{}", provider.as_str()))
}

fn load_fallback_secrets(path: &Path) -> HashMap<String, String> {
    if !path.exists() {
        return HashMap::new();
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_fallback_secrets(path: &Path, map: &HashMap<String, String>) -> Result<(), String> {
    let content = serde_json::to_string_pretty(map)
        .map_err(|e| format!("Failed to serialize secrets: {e}"))?;
    fs::write(path, content).map_err(|e| format!("Failed to save local secrets file: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

/// Saves an API key to the OS keyring, falling back cleanly to a 0600 local file
/// on minimal Linux environments without an active Secret Service daemon.
/// Returns the storage backend name used ("os_keyring" or "local_file").
pub fn store_api_key(
    app: &AppHandle,
    provider: ProviderKind,
    api_key: &str,
) -> Result<String, String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return delete_api_key(app, provider);
    }

    if let Ok(entry) = keyring_entry(provider) {
        if entry.set_password(trimmed).is_ok() {
            // Verify read-back: some Linux desktops (e.g., locked Secret Service) accept writes
            // or use ephemeral collections that do not return the secret on subsequent reads.
            if entry.get_password().ok().as_deref() == Some(trimmed) {
                // Remove any stale fallback copy
                let fallback = fallback_secrets_path(app)?;
                if fallback.exists() {
                    let mut map = load_fallback_secrets(&fallback);
                    if map.remove(provider.as_str()).is_some() {
                        let _ = save_fallback_secrets(&fallback, &map);
                    }
                }
                return Ok("os_keyring".into());
            }
        }
    }

    let fallback = fallback_secrets_path(app)?;
    let mut map = load_fallback_secrets(&fallback);
    map.insert(provider.as_str().to_string(), trimmed.to_string());
    save_fallback_secrets(&fallback, &map)?;
    Ok("local_file".into())
}

pub fn delete_api_key(app: &AppHandle, provider: ProviderKind) -> Result<String, String> {
    let mut used_keyring = false;
    if let Ok(entry) = keyring_entry(provider) {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {
                used_keyring = true;
            }
            Err(_) => {}
        }
    }

    let fallback = fallback_secrets_path(app)?;
    if fallback.exists() {
        let mut map = load_fallback_secrets(&fallback);
        if map.remove(provider.as_str()).is_some() {
            save_fallback_secrets(&fallback, &map)?;
        }
    }

    Ok(if used_keyring {
        "os_keyring".into()
    } else {
        "local_file".into()
    })
}

pub fn get_api_key(
    app: &AppHandle,
    provider: ProviderKind,
) -> Result<(Option<String>, String), String> {
    if let Ok(entry) = keyring_entry(provider) {
        match entry.get_password() {
            Ok(secret) if !secret.trim().is_empty() => {
                return Ok((Some(secret), "os_keyring".into()));
            }
            Ok(_) | Err(keyring::Error::NoEntry) => {
                // Check fallback file in case user saved there previously
                let fallback = fallback_secrets_path(app)?;
                let map = load_fallback_secrets(&fallback);
                if let Some(secret) = map.get(provider.as_str()).filter(|s| !s.trim().is_empty()) {
                    return Ok((Some(secret.clone()), "local_file".into()));
                }
                return Ok((None, "os_keyring".into()));
            }
            Err(_) => {}
        }
    }

    let fallback = fallback_secrets_path(app)?;
    let map = load_fallback_secrets(&fallback);
    let secret = map
        .get(provider.as_str())
        .filter(|s| !s.trim().is_empty())
        .cloned();
    Ok((secret, "local_file".into()))
}

pub fn mask_api_key(key: &str) -> String {
    let chars: Vec<char> = key.trim().chars().collect();
    if chars.len() <= 8 {
        return "••••••••".into();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().rev().take(4).rev().collect();
    format!("{prefix}••••••••{suffix}")
}

pub fn build_config_view(app: &AppHandle) -> Result<AIConfigView, String> {
    let persisted = load_persisted_config(app)?;
    let mut providers = HashMap::new();
    let mut storage_backend = "os_keyring".to_string();

    for kind in ProviderKind::all() {
        let key_name = kind.as_str().to_string();
        let saved = persisted.providers.get(&key_name);
        let (secret, backend) = get_api_key(app, kind)?;
        if backend == "local_file" {
            storage_backend = backend;
        }
        let has_api_key = secret.is_some();
        let masked_api_key = secret.as_deref().map(mask_api_key);
        let verified = persisted
            .verified_providers
            .get(&key_name)
            .copied()
            .unwrap_or(false);

        providers.insert(
            key_name,
            ProviderConfigView {
                provider: kind,
                model: saved.map(|s| s.model.clone()).unwrap_or_default(),
                base_url: saved.and_then(|s| s.base_url.clone()),
                has_api_key,
                masked_api_key,
                verified,
            },
        );
    }

    Ok(AIConfigView {
        active_provider: persisted.active_provider,
        storage_backend,
        stt_engine: persisted.stt_engine,
        local_whisper_model: persisted.local_whisper_model,
        providers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_long_and_short_keys() {
        assert_eq!(mask_api_key("AIzaSyD1234567890abcd"), "AIza••••••••abcd");
        assert_eq!(mask_api_key("short"), "••••••••");
    }
}
