use crate::ai::{
    complete_text, list_models, provider_catalog, ChatMessage, CompletionRequest,
    CompletionResponse, ProviderKind, ProviderMetadata,
};
use crate::audio::whisper::{
    delete_whisper_model as remove_whisper_model, download_whisper_model as fetch_whisper_model,
    list_whisper_models as get_whisper_models, WhisperModelStatus,
};
use crate::audio::{list_audio_devices as discover_audio_devices, AudioDevicesSnapshot};
use crate::interview::{
    AnswerStyle, CoachingCard, InterviewManager, InterviewMode, InterviewSessionConfig,
    RefineAction,
};
use crate::research::{build_company_briefing_prompt, gather_company_research};
use crate::storage::career::{
    build_career_organizer_prompt, extract_text_from_pdf_bytes, load_career_profile as load_career,
    save_career_profile as save_career, CareerProfile, DEFAULT_CAREER_TEMPLATE,
};
use crate::storage::companies::{
    add_and_activate_briefing, delete_briefing, load_company_store, set_active_briefing,
    update_briefing_markdown, CompanyBriefing, CompanyResearchStore,
};
use crate::storage::{
    build_config_view, delete_api_key, get_api_key, load_persisted_config, save_persisted_config,
    store_api_key, AIConfigView, SavedProviderSettings, SttEngine,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, LogicalSize, Size, State, WebviewWindow};

pub struct WindowModeState {
    pub compact: Mutex<bool>,
    pub normal_size: Mutex<Option<(f64, f64)>>,
}

impl Default for WindowModeState {
    fn default() -> Self {
        Self {
            compact: Mutex::new(false),
            normal_size: Mutex::new(None),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SaveAIConfigInput {
    pub active_provider: ProviderKind,
    pub model: String,
    pub base_url: Option<String>,
    /// If Some(non-empty), replaces the stored key for active_provider.
    /// If None, keeps the existing stored key untouched.
    pub api_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TestConnectionInput {
    pub provider: ProviderKind,
    pub model: String,
    pub base_url: Option<String>,
    /// Optional unsaved key typed by the user; falls back to stored key if omitted.
    pub api_key: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TestConnectionResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub reply_preview: String,
    pub message: String,
}

#[tauri::command]
pub fn get_provider_catalog() -> Vec<ProviderMetadata> {
    provider_catalog()
}

#[tauri::command]
pub fn load_ai_config(app: AppHandle) -> Result<AIConfigView, String> {
    build_config_view(&app)
}

#[tauri::command]
pub fn save_ai_config(app: AppHandle, input: SaveAIConfigInput) -> Result<AIConfigView, String> {
    let mut cfg = load_persisted_config(&app)?;
    cfg.active_provider = input.active_provider;

    let key_name = input.active_provider.as_str().to_string();
    let cleaned_base_url = input
        .base_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());

    cfg.providers.insert(
        key_name.clone(),
        SavedProviderSettings {
            model: input.model.trim().to_string(),
            base_url: cleaned_base_url,
        },
    );

    if let Some(raw_key) = input.api_key {
        let trimmed = raw_key.trim();
        if !trimmed.is_empty() {
            store_api_key(&app, input.active_provider, trimmed)?;
            // Reset verified flag until re-tested with the new key
            cfg.verified_providers.insert(key_name.clone(), false);
        }
    }

    // Validate that a key actually exists if this provider requires one
    let requires_key = provider_catalog()
        .into_iter()
        .find(|m| m.id == input.active_provider)
        .map(|m| m.requires_api_key)
        .unwrap_or(true);
    if requires_key {
        let (stored, _) = get_api_key(&app, input.active_provider)?;
        if stored.is_none() {
            return Err("Please paste an API key before saving this provider.".into());
        }
    }

    save_persisted_config(&app, &cfg)?;
    build_config_view(&app)
}

#[tauri::command]
pub fn clear_provider_api_key(
    app: AppHandle,
    provider: ProviderKind,
) -> Result<AIConfigView, String> {
    delete_api_key(&app, provider)?;
    let mut cfg = load_persisted_config(&app)?;
    cfg.verified_providers
        .insert(provider.as_str().to_string(), false);
    save_persisted_config(&app, &cfg)?;
    build_config_view(&app)
}

#[derive(Debug, Deserialize)]
pub struct ListModelsInput {
    pub provider: ProviderKind,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
}

#[tauri::command]
pub async fn list_provider_models(
    app: AppHandle,
    input: ListModelsInput,
) -> Result<Vec<String>, String> {
    let typed_key = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(ToString::to_string);

    let effective_key = match typed_key {
        Some(ref k) => Some(k.clone()),
        None => get_api_key(&app, input.provider)?.0,
    };

    list_models(
        input.provider,
        effective_key.as_deref(),
        input.base_url.as_deref(),
    )
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn test_ai_connection(
    app: AppHandle,
    input: TestConnectionInput,
) -> Result<TestConnectionResult, String> {
    let typed_key = input
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(ToString::to_string);

    let effective_key = match typed_key {
        Some(ref k) => Some(k.clone()),
        None => get_api_key(&app, input.provider)?.0,
    };

    let req = CompletionRequest {
        system_prompt: Some(
            "You are verifying an API connection for Interview Helper. Reply with a short greeting (max 6 words).".into(),
        ),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: "Reply with: Connection verified.".into(),
        }],
        max_tokens: 32,
        temperature: 0.0,
    };

    match complete_text(
        input.provider,
        &input.model,
        effective_key.as_deref(),
        input.base_url.as_deref(),
        req,
    )
    .await
    {
        Ok(res) => {
            // Persist the verified key, model, and base_url automatically so users don't lose
            // a working key after testing it!
            if let Some(ref k) = typed_key {
                store_api_key(&app, input.provider, k)?;
            }
            if let Ok(mut cfg) = load_persisted_config(&app) {
                let key_name = input.provider.as_str().to_string();
                cfg.active_provider = input.provider;
                cfg.providers.insert(
                    key_name.clone(),
                    SavedProviderSettings {
                        model: input.model.trim().to_string(),
                        base_url: input
                            .base_url
                            .as_deref()
                            .map(str::trim)
                            .filter(|u| !u.is_empty())
                            .map(ToString::to_string),
                    },
                );
                cfg.verified_providers.insert(key_name, true);
                let _ = save_persisted_config(&app, &cfg);
            }
            Ok(TestConnectionResult {
                ok: true,
                latency_ms: res.latency_ms,
                reply_preview: res.text,
                message: format!(
                    "Connected and saved successfully in {} ms.",
                    res.latency_ms
                ),
            })
        }
        Err(err) => Ok(TestConnectionResult {
            ok: false,
            latency_ms: 0,
            reply_preview: String::new(),
            message: err.to_string(),
        }),
    }
}

#[tauri::command]
pub fn set_compact_mode(
    window: WebviewWindow,
    state: State<WindowModeState>,
    compact: bool,
) -> Result<bool, String> {
    let mut is_compact = state.compact.lock().map_err(|e| e.to_string())?;
    let mut saved_normal = state.normal_size.lock().map_err(|e| e.to_string())?;

    if compact && !*is_compact {
        if let (Ok(outer), Ok(scale)) = (window.inner_size(), window.scale_factor()) {
            let logical_w = outer.width as f64 / scale;
            let logical_h = outer.height as f64 / scale;
            *saved_normal = Some((logical_w, logical_h));
        }

        window
            .set_size(Size::Logical(LogicalSize::new(410.0, 660.0)))
            .map_err(|e| format!("Failed to resize window: {e}"))?;
        window
            .set_always_on_top(true)
            .map_err(|e| format!("Failed to enable always-on-top: {e}"))?;
        *is_compact = true;
    } else if !compact && *is_compact {
        window
            .set_always_on_top(false)
            .map_err(|e| format!("Failed to disable always-on-top: {e}"))?;
        let (w, h) = saved_normal.unwrap_or((1120.0, 760.0));
        window
            .set_size(Size::Logical(LogicalSize::new(w.max(960.0), h.max(680.0))))
            .map_err(|e| format!("Failed to restore window size: {e}"))?;
        *is_compact = false;
    }

    Ok(*is_compact)
}

#[tauri::command]
pub fn get_compact_mode(state: State<WindowModeState>) -> Result<bool, String> {
    state
        .compact
        .lock()
        .map(|v| *v)
        .map_err(|e| e.to_string())
}

async fn run_active_ai(
    app: &AppHandle,
    req: CompletionRequest,
) -> Result<CompletionResponse, String> {
    let cfg = load_persisted_config(app)?;
    let provider = cfg.active_provider;
    let key_name = provider.as_str();
    let settings = cfg
        .providers
        .get(key_name)
        .ok_or_else(|| "Active AI provider settings not found. Open AI Setup first.".to_string())?;
    let (api_key, _) = get_api_key(app, provider)?;

    let meta = provider_catalog()
        .into_iter()
        .find(|m| m.id == provider);
    if meta.map(|m| m.requires_api_key).unwrap_or(true) && api_key.is_none() {
        return Err(
            "No API key configured for your active AI provider. Please open Step 1 (AI Setup) and connect your AI first."
                .into(),
        );
    }

    complete_text(
        provider,
        &settings.model,
        api_key.as_deref(),
        settings.base_url.as_deref(),
        req,
    )
    .await
    .map_err(|e| e.to_string())
}

fn strip_outer_markdown_fence(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.starts_with("```") && trimmed.ends_with("```") {
        let mut lines: Vec<&str> = trimmed.lines().collect();
        if lines.len() >= 2 {
            lines.remove(0);
            lines.pop();
            return lines.join("\n").trim().to_string();
        }
    }
    trimmed.to_string()
}

// ============================================================================
// Phase 2: Career Profile Commands
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct SaveCareerInput {
    pub content: String,
    pub raw_notes: String,
}

#[derive(Debug, Deserialize)]
pub struct OrganizeCareerInput {
    pub raw_notes: String,
    pub existing_content: Option<String>,
    pub language: String,
}

#[derive(Debug, Serialize)]
pub struct OrganizeCareerResult {
    pub structured_markdown: String,
    pub latency_ms: u64,
}

#[tauri::command]
pub fn load_career_profile(app: AppHandle) -> Result<CareerProfile, String> {
    load_career(&app)
}

#[tauri::command]
pub fn save_career_profile(
    app: AppHandle,
    input: SaveCareerInput,
) -> Result<CareerProfile, String> {
    save_career(&app, input.content, input.raw_notes)
}

#[tauri::command]
pub fn get_default_career_template() -> String {
    DEFAULT_CAREER_TEMPLATE.to_string()
}

#[tauri::command]
pub fn extract_pdf_text(bytes: Vec<u8>) -> Result<String, String> {
    extract_text_from_pdf_bytes(&bytes)
}

#[tauri::command]
pub async fn organize_career_with_ai(
    app: AppHandle,
    input: OrganizeCareerInput,
) -> Result<OrganizeCareerResult, String> {
    let notes = input.raw_notes.trim();
    if notes.is_empty() {
        return Err("Please paste or type your career notes before organizing with AI.".into());
    }

    let language = if input.language.trim().is_empty() {
        "English"
    } else {
        input.language.trim()
    };

    let mut user_prompt = format!("Here are my raw career notes / resume details:\n\n{notes}");
    if let Some(existing) = input.existing_content.as_deref() {
        let trimmed_existing = existing.trim();
        if !trimmed_existing.is_empty()
            && trimmed_existing != DEFAULT_CAREER_TEMPLATE.trim()
        {
            user_prompt.push_str(&format!(
                "\n\n---\nHere is my existing structured profile (merge and enrich it without losing accurate facts):\n\n{trimmed_existing}"
            ));
        }
    }

    let req = CompletionRequest {
        system_prompt: Some(build_career_organizer_prompt(language)),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: user_prompt,
        }],
        max_tokens: 3000,
        temperature: 0.2,
    };

    let res = run_active_ai(&app, req).await?;
    Ok(OrganizeCareerResult {
        structured_markdown: strip_outer_markdown_fence(&res.text),
        latency_ms: res.latency_ms,
    })
}

// ============================================================================
// Phase 2: Company & Role Research Commands
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct GenerateCompanyResearchInput {
    pub company_name: String,
    pub target_role: String,
    pub company_url: Option<String>,
    pub job_description: Option<String>,
    pub language: String,
}

#[derive(Debug, Serialize)]
pub struct GenerateCompanyResearchResult {
    pub briefing: CompanyBriefing,
    pub store: CompanyResearchStore,
    pub latency_ms: u64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBriefingInput {
    pub id: String,
    pub company_name: String,
    pub target_role: String,
    pub briefing_markdown: String,
}

#[tauri::command]
pub fn load_company_research(app: AppHandle) -> Result<CompanyResearchStore, String> {
    load_company_store(&app)
}

#[tauri::command]
pub async fn generate_company_research(
    app: AppHandle,
    input: GenerateCompanyResearchInput,
) -> Result<GenerateCompanyResearchResult, String> {
    let company_name = input.company_name.trim().to_string();
    let target_role = input.target_role.trim().to_string();

    if company_name.is_empty() {
        return Err("Please enter the company name.".into());
    }
    if target_role.is_empty() {
        return Err("Please enter the target role you are interviewing for.".into());
    }

    let language = if input.language.trim().is_empty() {
        "English".to_string()
    } else {
        input.language.trim().to_string()
    };

    let company_url = input
        .company_url
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let job_description = input
        .job_description
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    // 1. Gather public web research (DuckDuckGo + top pages)
    let bundle = gather_company_research(
        &company_name,
        &target_role,
        company_url.as_deref(),
    )
    .await?;

    // 2. Include customized career profile snippet if available so alignment section is tailored
    let career_snippet = load_career(&app)
        .ok()
        .filter(|p| p.is_customized)
        .map(|p| {
            let trimmed = p.content.trim();
            if trimmed.len() > 3500 {
                let mut end = 3500;
                while end > 0 && !trimmed.is_char_boundary(end) {
                    end -= 1;
                }
                format!("{}...", &trimmed[..end])
            } else {
                trimmed.to_string()
            }
        });

    let mut user_content = format!(
        "Company Name: {company_name}\nTarget Role: {target_role}\n"
    );
    if let Some(ref url) = company_url {
        user_content.push_str(&format!("Official Website: {url}\n"));
    }
    if let Some(ref jd) = job_description {
        user_content.push_str(&format!("\n--- Job Description ---\n{jd}\n"));
    }
    if let Some(ref career) = career_snippet {
        user_content.push_str(&format!(
            "\n--- Candidate Career Profile (for Role Alignment) ---\n{career}\n"
        ));
    }
    user_content.push_str(&format!(
        "\n--- Web Research Gathered ---\n{}\n",
        bundle.context_text
    ));

    let req = CompletionRequest {
        system_prompt: Some(build_company_briefing_prompt(&language)),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: user_content,
        }],
        max_tokens: 3000,
        temperature: 0.3,
    };

    let res = run_active_ai(&app, req).await?;
    let markdown = strip_outer_markdown_fence(&res.text);

    let (briefing, store) = add_and_activate_briefing(
        &app,
        company_name,
        target_role,
        company_url,
        job_description,
        language,
        markdown,
        bundle.sources,
    )?;

    Ok(GenerateCompanyResearchResult {
        briefing,
        store,
        latency_ms: res.latency_ms,
    })
}

#[tauri::command]
pub fn update_company_briefing(
    app: AppHandle,
    input: UpdateBriefingInput,
) -> Result<CompanyResearchStore, String> {
    update_briefing_markdown(
        &app,
        &input.id,
        input.company_name.trim().to_string(),
        input.target_role.trim().to_string(),
        input.briefing_markdown,
    )
}

#[tauri::command]
pub fn set_active_company_briefing(
    app: AppHandle,
    id: Option<String>,
) -> Result<CompanyResearchStore, String> {
    set_active_briefing(&app, id)
}

#[tauri::command]
pub fn delete_company_briefing(
    app: AppHandle,
    id: String,
) -> Result<CompanyResearchStore, String> {
    delete_briefing(&app, &id)
}

// ============================================================================
// Phase 3: Audio & Live Interview Commands
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct AudioTestInput {
    pub system_device_id: Option<String>,
    pub mic_device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateInterviewPrefsInput {
    pub mode: InterviewMode,
    pub style: AnswerStyle,
    pub language: String,
    pub auto_assist: bool,
}

#[tauri::command]
pub fn list_audio_devices() -> Result<AudioDevicesSnapshot, String> {
    discover_audio_devices()
}

#[tauri::command]
pub fn start_audio_test(
    app: AppHandle,
    manager: State<InterviewManager>,
    input: AudioTestInput,
) -> Result<(), String> {
    manager.start_audio_test(app, input.system_device_id, input.mic_device_id)
}

#[tauri::command]
pub fn stop_audio_test(manager: State<InterviewManager>) -> Result<(), String> {
    manager.stop_audio_test();
    Ok(())
}

#[tauri::command]
pub fn start_interview_session(
    app: AppHandle,
    manager: State<InterviewManager>,
    config: InterviewSessionConfig,
) -> Result<(), String> {
    manager.start_session(app, config)
}

#[tauri::command]
pub fn pause_interview_session(
    manager: State<InterviewManager>,
    paused: bool,
) -> Result<bool, String> {
    manager.set_paused(paused)
}

#[tauri::command]
pub fn stop_interview_session(
    app: AppHandle,
    manager: State<InterviewManager>,
) -> Result<(), String> {
    manager.stop_session(&app);
    Ok(())
}

#[tauri::command]
pub fn update_interview_preferences(
    manager: State<InterviewManager>,
    input: UpdateInterviewPrefsInput,
) -> Result<(), String> {
    manager.update_preferences(input.mode, input.style, input.language, input.auto_assist)
}

#[tauri::command]
pub async fn ask_manual_interview_question(
    app: AppHandle,
    manager: State<'_, InterviewManager>,
    question: String,
) -> Result<CoachingCard, String> {
    manager.ask_manual_question(app, question).await
}

#[tauri::command]
pub async fn trigger_interview_answer_now(
    app: AppHandle,
    manager: State<'_, InterviewManager>,
) -> Result<(), String> {
    manager.trigger_answer_now(app).await
}

#[tauri::command]
pub async fn refine_interview_answer(
    app: AppHandle,
    manager: State<'_, InterviewManager>,
    action: RefineAction,
) -> Result<CoachingCard, String> {
    manager.refine_last_answer(app, action).await
}

// ============================================================================
// Phase 4: Speech-to-Text Engine & Local Whisper Model Manager
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct SaveSttConfigInput {
    pub stt_engine: SttEngine,
    pub local_whisper_model: String,
}

#[tauri::command]
pub fn save_stt_config(
    app: AppHandle,
    input: SaveSttConfigInput,
) -> Result<AIConfigView, String> {
    let mut cfg = load_persisted_config(&app)?;
    cfg.stt_engine = input.stt_engine;
    if !input.local_whisper_model.trim().is_empty() {
        cfg.local_whisper_model = input.local_whisper_model.trim().to_string();
    }
    save_persisted_config(&app, &cfg)?;
    build_config_view(&app)
}

#[tauri::command]
pub fn list_whisper_models(app: AppHandle) -> Result<Vec<WhisperModelStatus>, String> {
    get_whisper_models(&app)
}

#[tauri::command]
pub async fn download_whisper_model(
    app: AppHandle,
    model_id: String,
) -> Result<Vec<WhisperModelStatus>, String> {
    fetch_whisper_model(app, model_id).await
}

#[tauri::command]
pub fn delete_whisper_model(
    app: AppHandle,
    model_id: String,
) -> Result<Vec<WhisperModelStatus>, String> {
    remove_whisper_model(&app, &model_id)
}
