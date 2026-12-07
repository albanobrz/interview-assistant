use crate::ai::audio::transcribe_wav_audio;
use crate::ai::{complete_text, provider_catalog, ChatMessage, CompletionRequest, ProviderKind};
use crate::audio::whisper::transcribe_samples_local;
use crate::audio::{
    compute_meter_level, encode_wav_16k_mono, start_device_capture, AudioLevelsEvent,
    CaptureHandle, SpeechSegmenter,
};
use crate::storage::career::load_career_profile;
use crate::storage::companies::load_company_store;
use crate::storage::{get_api_key, load_persisted_config, SttEngine};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterviewMode {
    Hr,
    Technical,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerStyle {
    Bullets,
    Detailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    Interviewer,
    Candidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefineAction {
    Shorter,
    StarFormat,
    DeeperTechnical,
}

fn default_vad_sensitivity() -> String {
    "balanced".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewSessionConfig {
    pub mode: InterviewMode,
    pub style: AnswerStyle,
    pub language: String,
    pub company_id: Option<String>,
    pub system_device_id: Option<String>,
    pub mic_device_id: Option<String>,
    pub capture_system: bool,
    pub capture_mic: bool,
    pub auto_assist: bool,
    #[serde(default = "default_vad_sensitivity")]
    pub vad_sensitivity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptEntry {
    pub id: String,
    pub speaker: Speaker,
    pub text: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoachingCard {
    pub id: String,
    pub trigger_text: String,
    pub answer_markdown: String,
    pub mode: InterviewMode,
    pub style: AnswerStyle,
    pub latency_ms: u64,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoachingStatusEvent {
    pub state: String, // "idle" | "transcribing" | "thinking" | "error"
    pub message: Option<String>,
}

struct AudioTestHandles {
    system: Option<CaptureHandle>,
    mic: Option<CaptureHandle>,
    emitter_stop: Arc<AtomicBool>,
}

struct LiveSessionRuntime {
    config: Arc<Mutex<InterviewSessionConfig>>,
    paused: Arc<AtomicBool>,
    emitter_stop: Arc<AtomicBool>,
    system_capture: Option<CaptureHandle>,
    mic_capture: Option<CaptureHandle>,
    system_vad: Arc<Mutex<SpeechSegmenter>>,
    mic_vad: Arc<Mutex<SpeechSegmenter>>,
    utterance_tx: mpsc::UnboundedSender<(Speaker, Vec<i16>, bool)>,
    transcript: Arc<Mutex<Vec<TranscriptEntry>>>,
    cards: Arc<Mutex<Vec<CoachingCard>>>,
}

pub struct InterviewManager {
    audio_test: Mutex<Option<AudioTestHandles>>,
    live: Mutex<Option<LiveSessionRuntime>>,
}

impl Default for InterviewManager {
    fn default() -> Self {
        Self {
            audio_test: Mutex::new(None),
            live: Mutex::new(None),
        }
    }
}

impl InterviewManager {
    pub fn start_audio_test(
        &self,
        app: AppHandle,
        system_device_id: Option<String>,
        mic_device_id: Option<String>,
    ) -> Result<(), String> {
        self.stop_audio_test();

        let sys_bits = Arc::new(AtomicU32::new(0));
        let mic_bits = Arc::new(AtomicU32::new(0));

        let system_handle = if let Some(dev_id) = system_device_id.filter(|s| !s.trim().is_empty()) {
            let bits = sys_bits.clone();
            Some(start_device_capture(dev_id, true, move |frame| {
                let lvl = compute_meter_level(frame);
                bits.store(lvl.to_bits(), Ordering::Relaxed);
            })?)
        } else {
            None
        };

        let mic_handle = if let Some(dev_id) = mic_device_id.filter(|s| !s.trim().is_empty()) {
            let bits = mic_bits.clone();
            Some(start_device_capture(dev_id, false, move |frame| {
                let lvl = compute_meter_level(frame);
                bits.store(lvl.to_bits(), Ordering::Relaxed);
            })?)
        } else {
            None
        };

        let emitter_stop = Arc::new(AtomicBool::new(false));
        let stop_clone = emitter_stop.clone();

        tauri::async_runtime::spawn(async move {
            while !stop_clone.load(Ordering::Relaxed) {
                let payload = AudioLevelsEvent {
                    system_level: f32::from_bits(sys_bits.load(Ordering::Relaxed)),
                    mic_level: f32::from_bits(mic_bits.load(Ordering::Relaxed)),
                };
                let _ = app.emit("audio-levels", payload);
                tokio::time::sleep(Duration::from_millis(70)).await;
            }
            let _ = app.emit(
                "audio-levels",
                AudioLevelsEvent {
                    system_level: 0.0,
                    mic_level: 0.0,
                },
            );
        });

        let mut guard = self.audio_test.lock().map_err(|e| e.to_string())?;
        *guard = Some(AudioTestHandles {
            system: system_handle,
            mic: mic_handle,
            emitter_stop,
        });
        Ok(())
    }

    pub fn stop_audio_test(&self) {
        if let Ok(mut guard) = self.audio_test.lock() {
            if let Some(handles) = guard.take() {
                handles.emitter_stop.store(true, Ordering::SeqCst);
                if let Some(h) = handles.system {
                    h.stop();
                }
                if let Some(h) = handles.mic {
                    h.stop();
                }
            }
        }
    }

    pub fn start_session(
        &self,
        app: AppHandle,
        config: InterviewSessionConfig,
    ) -> Result<(), String> {
        self.stop_audio_test();
        self.stop_session(&app);

        // Validate AI provider is ready before starting live session
        let persisted = load_persisted_config(&app)?;
        let meta = provider_catalog()
            .into_iter()
            .find(|p| p.id == persisted.active_provider);
        let (api_key, _) = get_api_key(&app, persisted.active_provider)?;
        if meta.map(|m| m.requires_api_key).unwrap_or(true) && api_key.is_none() {
            return Err(
                "Please connect and test your AI provider in Step 1 (AI Setup) before starting a live interview."
                    .into(),
            );
        }

        let paused = Arc::new(AtomicBool::new(false));
        let emitter_stop = Arc::new(AtomicBool::new(false));
        let sys_bits = Arc::new(AtomicU32::new(0));
        let mic_bits = Arc::new(AtomicU32::new(0));

        let (sys_thresh, mic_thresh) = match config.vad_sensitivity.as_str() {
            "sensitive" => (0.008, 0.011),
            "noisy_room" => (0.024, 0.030),
            _ => (0.014, 0.018),
        };

        let system_vad = Arc::new(Mutex::new(SpeechSegmenter::new(sys_thresh)));
        let mic_vad = Arc::new(Mutex::new(SpeechSegmenter::new(mic_thresh)));
        let shared_config = Arc::new(Mutex::new(config.clone()));
        let transcript = Arc::new(Mutex::new(Vec::<TranscriptEntry>::new()));
        let cards = Arc::new(Mutex::new(Vec::<CoachingCard>::new()));

        let (utterance_tx, mut utterance_rx) =
            mpsc::unbounded_channel::<(Speaker, Vec<i16>, bool)>();

        // Start System Output (Interviewer) capture if enabled
        let system_capture = if config.capture_system {
            if let Some(dev_id) = config
                .system_device_id
                .clone()
                .filter(|s| !s.trim().is_empty())
            {
                let bits = sys_bits.clone();
                let vad = system_vad.clone();
                let paused_flag = paused.clone();
                let tx = utterance_tx.clone();
                Some(start_device_capture(dev_id, true, move |frame| {
                    if paused_flag.load(Ordering::Relaxed) {
                        bits.store(0.0f32.to_bits(), Ordering::Relaxed);
                        return;
                    }
                    let lvl = compute_meter_level(frame);
                    bits.store(lvl.to_bits(), Ordering::Relaxed);
                    if let Ok(mut seg) = vad.lock() {
                        if let Some(samples) = seg.push_frame(frame) {
                            let _ = tx.send((Speaker::Interviewer, samples, false));
                        }
                    }
                })?)
            } else {
                None
            }
        } else {
            None
        };

        // Start Microphone (Candidate) capture if enabled
        let mic_capture = if config.capture_mic {
            if let Some(dev_id) = config
                .mic_device_id
                .clone()
                .filter(|s| !s.trim().is_empty())
            {
                let bits = mic_bits.clone();
                let vad = mic_vad.clone();
                let paused_flag = paused.clone();
                let tx = utterance_tx.clone();
                Some(start_device_capture(dev_id, false, move |frame| {
                    if paused_flag.load(Ordering::Relaxed) {
                        bits.store(0.0f32.to_bits(), Ordering::Relaxed);
                        return;
                    }
                    let lvl = compute_meter_level(frame);
                    bits.store(lvl.to_bits(), Ordering::Relaxed);
                    if let Ok(mut seg) = vad.lock() {
                        if let Some(samples) = seg.push_frame(frame) {
                            let _ = tx.send((Speaker::Candidate, samples, false));
                        }
                    }
                })?)
            } else {
                None
            }
        } else {
            None
        };

        // Audio level emitter task
        {
            let app_clone = app.clone();
            let stop_clone = emitter_stop.clone();
            tauri::async_runtime::spawn(async move {
                while !stop_clone.load(Ordering::Relaxed) {
                    let payload = AudioLevelsEvent {
                        system_level: f32::from_bits(sys_bits.load(Ordering::Relaxed)),
                        mic_level: f32::from_bits(mic_bits.load(Ordering::Relaxed)),
                    };
                    let _ = app_clone.emit("audio-levels", payload);
                    tokio::time::sleep(Duration::from_millis(75)).await;
                }
                let _ = app_clone.emit(
                    "audio-levels",
                    AudioLevelsEvent {
                        system_level: 0.0,
                        mic_level: 0.0,
                    },
                );
            });
        }

        // Async transcription + auto-coaching pipeline
        {
            let app_clone = app.clone();
            let cfg_clone = shared_config.clone();
            let transcript_clone = transcript.clone();
            let cards_clone = cards.clone();

            tauri::async_runtime::spawn(async move {
                while let Some((speaker, samples, force_answer)) = utterance_rx.recv().await {
                    let current_cfg = match cfg_clone.lock() {
                        Ok(g) => g.clone(),
                        Err(_) => continue,
                    };

                    let _ = app_clone.emit(
                        "interview-coaching-status",
                        CoachingStatusEvent {
                            state: "transcribing".into(),
                            message: Some(match speaker {
                                Speaker::Interviewer => "Listening to interviewer...".into(),
                                Speaker::Candidate => "Transcribing your reply...".into(),
                            }),
                        },
                    );

                    let transcribed = transcribe_active_engine(&app_clone, samples, &current_cfg.language).await;

                    match transcribed {
                        Ok(text) if !text.is_empty() => {
                            let entry = TranscriptEntry {
                                id: Uuid::new_v4().to_string(),
                                speaker,
                                text: text.clone(),
                                timestamp: Utc::now().to_rfc3339(),
                            };
                            if let Ok(mut t) = transcript_clone.lock() {
                                t.push(entry.clone());
                            }
                            let _ = app_clone.emit("interview-transcript", entry);

                            let should_coach = force_answer
                                || (speaker == Speaker::Interviewer
                                    && current_cfg.auto_assist
                                    && looks_like_prompt(&text));

                            if should_coach {
                                generate_and_emit_coaching(
                                    &app_clone,
                                    &current_cfg,
                                    &transcript_clone,
                                    &cards_clone,
                                    &text,
                                    None,
                                )
                                .await;
                            } else {
                                let _ = app_clone.emit(
                                    "interview-coaching-status",
                                    CoachingStatusEvent {
                                        state: "idle".into(),
                                        message: None,
                                    },
                                );
                            }
                        }
                        Ok(_) => {
                            let _ = app_clone.emit(
                                "interview-coaching-status",
                                CoachingStatusEvent {
                                    state: "idle".into(),
                                    message: None,
                                },
                            );
                        }
                        Err(err_msg) => {
                            let _ = app_clone.emit(
                                "interview-coaching-status",
                                CoachingStatusEvent {
                                    state: "error".into(),
                                    message: Some(err_msg),
                                },
                            );
                        }
                    }
                }
            });
        }

        let mut guard = self.live.lock().map_err(|e| e.to_string())?;
        *guard = Some(LiveSessionRuntime {
            config: shared_config,
            paused,
            emitter_stop,
            system_capture,
            mic_capture,
            system_vad,
            mic_vad,
            utterance_tx,
            transcript,
            cards,
        });

        Ok(())
    }

    pub fn set_paused(&self, paused: bool) -> Result<bool, String> {
        let guard = self.live.lock().map_err(|e| e.to_string())?;
        let Some(rt) = guard.as_ref() else {
            return Err("No active interview session.".into());
        };
        rt.paused.store(paused, Ordering::SeqCst);
        if paused {
            if let Ok(mut v) = rt.system_vad.lock() {
                v.reset();
            }
            if let Ok(mut v) = rt.mic_vad.lock() {
                v.reset();
            }
        }
        Ok(paused)
    }

    pub fn update_preferences(
        &self,
        mode: InterviewMode,
        style: AnswerStyle,
        language: String,
        auto_assist: bool,
    ) -> Result<(), String> {
        let guard = self.live.lock().map_err(|e| e.to_string())?;
        if let Some(rt) = guard.as_ref() {
            if let Ok(mut cfg) = rt.config.lock() {
                cfg.mode = mode;
                cfg.style = style;
                cfg.language = language;
                cfg.auto_assist = auto_assist;
            }
        }
        Ok(())
    }

    pub fn stop_session(&self, app: &AppHandle) {
        if let Ok(mut guard) = self.live.lock() {
            if let Some(rt) = guard.take() {
                rt.emitter_stop.store(true, Ordering::SeqCst);
                if let Some(h) = rt.system_capture {
                    h.stop();
                }
                if let Some(h) = rt.mic_capture {
                    h.stop();
                }
                // Dropping rt closes utterance_tx and finishes the worker cleanly
            }
        }
        let _ = app.emit(
            "interview-coaching-status",
            CoachingStatusEvent {
                state: "idle".into(),
                message: None,
            },
        );
    }

    pub async fn ask_manual_question(
        &self,
        app: AppHandle,
        question: String,
    ) -> Result<CoachingCard, String> {
        let trimmed = question.trim().to_string();
        if trimmed.is_empty() {
            return Err("Please enter a question to generate coaching.".into());
        }

        let (cfg, transcript_arc, cards_arc) = {
            let guard = self.live.lock().map_err(|e| e.to_string())?;
            let rt = guard
                .as_ref()
                .ok_or_else(|| "Start the interview session first.".to_string())?;
            let cfg = rt.config.lock().map_err(|e| e.to_string())?.clone();
            (cfg, rt.transcript.clone(), rt.cards.clone())
        };

        let entry = TranscriptEntry {
            id: Uuid::new_v4().to_string(),
            speaker: Speaker::Interviewer,
            text: trimmed.clone(),
            timestamp: Utc::now().to_rfc3339(),
        };
        if let Ok(mut t) = transcript_arc.lock() {
            t.push(entry.clone());
        }
        let _ = app.emit("interview-transcript", entry);

        generate_and_emit_coaching(&app, &cfg, &transcript_arc, &cards_arc, &trimmed, None)
            .await
            .ok_or_else(|| "Failed to generate coaching response.".into())
    }

    pub async fn trigger_answer_now(&self, app: AppHandle) -> Result<(), String> {
        // 1. If the interviewer channel currently has buffered speech, flush it immediately!
        let (flushed_samples, tx, cfg, transcript_arc, cards_arc) = {
            let guard = self.live.lock().map_err(|e| e.to_string())?;
            let rt = guard
                .as_ref()
                .ok_or_else(|| "No active interview session.".to_string())?;
            let flushed = rt
                .system_vad
                .lock()
                .ok()
                .and_then(|mut vad| vad.flush_now());
            let cfg = rt.config.lock().map_err(|e| e.to_string())?.clone();
            (
                flushed,
                rt.utterance_tx.clone(),
                cfg,
                rt.transcript.clone(),
                rt.cards.clone(),
            )
        };

        if let Some(samples) = flushed_samples {
            let _ = tx.send((Speaker::Interviewer, samples, true));
            return Ok(());
        }

        // 2. Otherwise answer based on the latest interviewer transcript turns
        let latest_prompt = {
            let t = transcript_arc.lock().map_err(|e| e.to_string())?;
            t.iter()
                .rev()
                .find(|e| e.speaker == Speaker::Interviewer)
                .map(|e| e.text.clone())
                .or_else(|| t.last().map(|e| e.text.clone()))
        };

        let Some(prompt) = latest_prompt else {
            return Err(
                "No interviewer speech captured yet. Wait for a question or type one below."
                    .into(),
            );
        };

        generate_and_emit_coaching(&app, &cfg, &transcript_arc, &cards_arc, &prompt, None).await;
        Ok(())
    }

    pub async fn refine_last_answer(
        &self,
        app: AppHandle,
        action: RefineAction,
    ) -> Result<CoachingCard, String> {
        let (cfg, transcript_arc, cards_arc, last_card) = {
            let guard = self.live.lock().map_err(|e| e.to_string())?;
            let rt = guard
                .as_ref()
                .ok_or_else(|| "No active interview session.".to_string())?;
            let cfg = rt.config.lock().map_err(|e| e.to_string())?.clone();
            let last = rt.cards.lock().map_err(|e| e.to_string())?.last().cloned();
            (cfg, rt.transcript.clone(), rt.cards.clone(), last)
        };

        let last = last_card.ok_or_else(|| "No coaching response to refine yet.".to_string())?;
        let extra = match action {
            RefineAction::Shorter => format!(
                "Rewrite your previous coaching response into 3 ultra-short, punchy bullet points that can be glanced at in 2 seconds:\n\nPrevious answer:\n{}",
                last.answer_markdown
            ),
            RefineAction::StarFormat => format!(
                "Reframe the answer to the interviewer's question strictly using the **STAR format** (**Situation**, **Task**, **Action**, **Result**) grounded ONLY in the candidate's real Career Profile:\n\nQuestion: {}",
                last.trigger_text
            ),
            RefineAction::DeeperTechnical => format!(
                "Expand the answer to the interviewer's question with deeper technical reasoning, architecture trade-offs, edge cases, and concrete metrics from the candidate's Career Profile:\n\nQuestion: {}",
                last.trigger_text
            ),
        };

        generate_and_emit_coaching(
            &app,
            &cfg,
            &transcript_arc,
            &cards_arc,
            &last.trigger_text,
            Some(extra),
        )
        .await
        .ok_or_else(|| "Failed to refine coaching response.".into())
    }
}

fn looks_like_prompt(text: &str) -> bool {
    let words = text.split_whitespace().count();
    words >= 3 || text.contains('?')
}

async fn transcribe_active_engine(
    app: &AppHandle,
    samples: Vec<i16>,
    language: &str,
) -> Result<String, String> {
    let cfg = load_persisted_config(app)?;

    match cfg.stt_engine {
        SttEngine::LocalWhisper => {
            let app_clone = app.clone();
            let model_id = cfg.local_whisper_model.clone();
            let lang = language.to_string();
            tokio::task::spawn_blocking(move || {
                transcribe_samples_local(&app_clone, &model_id, &samples, &lang)
            })
            .await
            .map_err(|e| format!("Local Whisper worker panicked: {e}"))?
        }
        SttEngine::GroqWhisper => {
            let wav = encode_wav_16k_mono(&samples);
            let (api_key, _) = get_api_key(app, ProviderKind::Groq)?;
            transcribe_wav_audio(
                ProviderKind::Groq,
                "whisper-large-v3-turbo",
                api_key.as_deref(),
                &wav,
                language,
            )
            .await
            .map_err(|e| format!("Groq Whisper error (check Groq API key in AI Setup): {e}"))
        }
        SttEngine::OpenaiWhisper => {
            let wav = encode_wav_16k_mono(&samples);
            let (api_key, _) = get_api_key(app, ProviderKind::Openai)?;
            transcribe_wav_audio(
                ProviderKind::Openai,
                "whisper-1",
                api_key.as_deref(),
                &wav,
                language,
            )
            .await
            .map_err(|e| format!("OpenAI Whisper error (check OpenAI API key in AI Setup): {e}"))
        }
        SttEngine::ProviderAuto => {
            let wav = encode_wav_16k_mono(&samples);
            let provider = cfg.active_provider;
            let settings = cfg
                .providers
                .get(provider.as_str())
                .ok_or_else(|| "Active AI provider not configured.".to_string())?;
            let (api_key, _) = get_api_key(app, provider)?;

            transcribe_wav_audio(
                provider,
                &settings.model,
                api_key.as_deref(),
                &wav,
                language,
            )
            .await
            .map_err(|e| e.to_string())
        }
    }
}

pub fn build_live_interview_system_prompt(
    mode: InterviewMode,
    style: AnswerStyle,
    language: &str,
    career_markdown: Option<&str>,
    company_briefing: Option<(&str, &str, &str)>, // (company_name, target_role, briefing_md)
) -> String {
    let mode_guidance = match mode {
        InterviewMode::Hr => {
            "INTERVIEW MODE: HR / Behavioral Interview.\n\
             Focus on culture fit, authentic communication, career motivation, collaboration, soft skills, and concise STAR stories drawn from the candidate's real history. Keep tone warm, confident, and human."
        }
        InterviewMode::Technical => {
            "INTERVIEW MODE: Technical Interview.\n\
             Focus on crisp technical accuracy, architecture/design trade-offs, debugging approach, concrete systems/tools the candidate has actually used, complexity/scalability considerations, and clear step-by-step reasoning."
        }
        InterviewMode::Mixed => {
            "INTERVIEW MODE: Mixed (HR + Technical) Interview.\n\
             Adapt seamlessly: answer behavioral/culture questions with authentic STAR talking points, and answer technical/domain questions with clear structured reasoning and real project examples."
        }
    };

    let style_guidance = match style {
        AnswerStyle::Bullets => {
            "RESPONSE FORMAT: Fast Scannable Bullet Points.\n\
             - Give 3 to 5 crisp bullet points with **bold lead-ins** so the candidate can glance for 2 seconds and speak naturally.\n\
             - Keep total length concise (roughly 80–150 words) — avoid long paragraphs."
        }
        AnswerStyle::Detailed => {
            "RESPONSE FORMAT: Detailed Spoken Guidance.\n\
             - Structure clearly: **1. Direct Answer**, **2. Real Example / Evidence**, **3. Tie-back to Role/Company**.\n\
             - Write in natural first-person phrasing the candidate can adapt easily while speaking (roughly 150–260 words)."
        }
    };

    let lang_guidance = if language.eq_ignore_ascii_case("auto") || language.trim().is_empty() {
        "LANGUAGE: Respond in the SAME language the interviewer used in their latest question."
            .to_string()
    } else {
        format!("LANGUAGE: Always respond in {language}.")
    };

    let mut prompt = format!(
        "You are a real-time silent interview copilot assisting a job candidate live during an interview.\n\
         \n\
         {mode_guidance}\n\
         \n\
         {style_guidance}\n\
         \n\
         {lang_guidance}\n\
         \n\
         STRICT GROUNDING RULES:\n\
         1. Base personal examples, projects, roles, metrics, and skills STRICTLY on the Candidate Career Profile below.\n\
         2. NEVER invent fake jobs, fake metrics, or pretend the candidate used a tool not in their profile.\n\
         3. If asked about a skill or scenario missing from the profile, give a brief honest pivot connecting to the closest real transferable experience.\n\
         4. Skip generic filler like 'Great question!' or 'Here is how you can answer:' — jump straight into the actionable talking points.\n"
    );

    if let Some((company, role, briefing)) = company_briefing {
        prompt.push_str(&format!(
            "\n=== TARGET COMPANY & ROLE ===\nCompany: {company}\nTarget Role: {role}\n\n{}\n",
            truncate_context(briefing, 3500)
        ));
    }

    if let Some(career) = career_markdown {
        prompt.push_str(&format!(
            "\n=== CANDIDATE CAREER PROFILE (SOURCE OF TRUTH) ===\n{}\n",
            truncate_context(career, 6000)
        ));
    }

    prompt
}

fn truncate_context(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

async fn generate_and_emit_coaching(
    app: &AppHandle,
    session_cfg: &InterviewSessionConfig,
    transcript_arc: &Arc<Mutex<Vec<TranscriptEntry>>>,
    cards_arc: &Arc<Mutex<Vec<CoachingCard>>>,
    trigger_text: &str,
    custom_instruction: Option<String>,
) -> Option<CoachingCard> {
    let _ = app.emit(
        "interview-coaching-status",
        CoachingStatusEvent {
            state: "thinking".into(),
            message: Some("Generating tailored talking points...".into()),
        },
    );

    // Load Career Profile & selected Company Briefing
    let career_md = load_career_profile(app)
        .ok()
        .filter(|p| p.is_customized)
        .map(|p| p.content);

    let company_info = load_company_store(app).ok().and_then(|store| {
        let target_id = session_cfg
            .company_id
            .as_deref()
            .or(store.active_id.as_deref());
        target_id
            .and_then(|id| store.briefings.into_iter().find(|b| b.id == id))
    });

    let company_tuple = company_info.as_ref().map(|b| {
        (
            b.company_name.as_str(),
            b.target_role.as_str(),
            b.briefing_markdown.as_str(),
        )
    });

    let system_prompt = build_live_interview_system_prompt(
        session_cfg.mode,
        session_cfg.style,
        &session_cfg.language,
        career_md.as_deref(),
        company_tuple,
    );

    // Build recent transcript context (last 12 turns)
    let recent_history = transcript_arc
        .lock()
        .ok()
        .map(|t| {
            let start = t.len().saturating_sub(12);
            t[start..]
                .iter()
                .map(|entry| {
                    let who = match entry.speaker {
                        Speaker::Interviewer => "Interviewer",
                        Speaker::Candidate => "Candidate",
                    };
                    format!("[{who}]: {}", entry.text)
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();

    let user_message = if let Some(custom) = custom_instruction {
        format!(
            "Recent Interview Transcript:\n{recent_history}\n\nInstruction:\n{custom}"
        )
    } else {
        format!(
            "Recent Interview Transcript:\n{recent_history}\n\nLatest interviewer prompt to answer now:\n\"{trigger_text}\""
        )
    };

    let persisted = match load_persisted_config(app) {
        Ok(c) => c,
        Err(e) => {
            let _ = app.emit(
                "interview-coaching-status",
                CoachingStatusEvent {
                    state: "error".into(),
                    message: Some(e),
                },
            );
            return None;
        }
    };

    let provider = persisted.active_provider;
    let Some(settings) = persisted.providers.get(provider.as_str()) else {
        let _ = app.emit(
            "interview-coaching-status",
            CoachingStatusEvent {
                state: "error".into(),
                message: Some("Active AI provider settings not found.".into()),
            },
        );
        return None;
    };
    let api_key = get_api_key(app, provider).ok().and_then(|(k, _)| k);

    let req = CompletionRequest {
        system_prompt: Some(system_prompt),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: user_message,
        }],
        max_tokens: match session_cfg.style {
            AnswerStyle::Bullets => 550,
            AnswerStyle::Detailed => 950,
        },
        temperature: 0.35,
    };

    match complete_text(
        provider,
        &settings.model,
        api_key.as_deref(),
        settings.base_url.as_deref(),
        req,
    )
    .await
    {
        Ok(res) => {
            let card = CoachingCard {
                id: Uuid::new_v4().to_string(),
                trigger_text: trigger_text.to_string(),
                answer_markdown: res.text,
                mode: session_cfg.mode,
                style: session_cfg.style,
                latency_ms: res.latency_ms,
                timestamp: Utc::now().to_rfc3339(),
            };
            if let Ok(mut list) = cards_arc.lock() {
                list.push(card.clone());
            }
            let _ = app.emit("interview-coaching-card", card.clone());
            let _ = app.emit(
                "interview-coaching-status",
                CoachingStatusEvent {
                    state: "idle".into(),
                    message: None,
                },
            );
            Some(card)
        }
        Err(err) => {
            let _ = app.emit(
                "interview-coaching-status",
                CoachingStatusEvent {
                    state: "error".into(),
                    message: Some(err.to_string()),
                },
            );
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_specialized_prompts_for_modes_and_styles() {
        let p = build_live_interview_system_prompt(
            InterviewMode::Technical,
            AnswerStyle::Bullets,
            "Portuguese",
            Some("# Career Profile\nBuilt Rust APIs"),
            Some(("Stripe", "Backend Engineer", "Payments infrastructure")),
        );
        assert!(p.contains("Technical Interview"));
        assert!(p.contains("Bullet Points"));
        assert!(p.contains("Portuguese"));
        assert!(p.contains("Built Rust APIs"));
        assert!(p.contains("Stripe"));
    }
}
