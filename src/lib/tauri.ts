import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AIConfigView,
  AnswerStyle,
  AudioDevicesSnapshot,
  AudioLevelsEvent,
  CareerProfile,
  CoachingCard,
  CoachingStatusEvent,
  CompanyResearchStore,
  GenerateCompanyResearchInput,
  GenerateCompanyResearchResult,
  InterviewMode,
  InterviewSessionConfig,
  ListModelsInput,
  OrganizeCareerInput,
  OrganizeCareerResult,
  ProviderKind,
  ProviderMetadata,
  RefineAction,
  SaveAIConfigInput,
  SaveCareerInput,
  SttEngine,
  TestConnectionInput,
  TestConnectionResult,
  TranscriptEntry,
  UpdateBriefingInput,
  WhisperDownloadProgress,
  WhisperModelStatus,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function getProviderCatalog(): Promise<ProviderMetadata[]> {
  if (!isTauriRuntime()) {
    return BROWSER_FALLBACK_CATALOG;
  }
  return invoke<ProviderMetadata[]>("get_provider_catalog");
}

export async function loadAIConfig(): Promise<AIConfigView> {
  if (!isTauriRuntime()) {
    return BROWSER_FALLBACK_CONFIG;
  }
  return invoke<AIConfigView>("load_ai_config");
}

export async function saveAIConfig(input: SaveAIConfigInput): Promise<AIConfigView> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected. Launch via `npm run tauri dev` to persist settings.");
  }
  return invoke<AIConfigView>("save_ai_config", { input });
}

export async function clearProviderApiKey(provider: ProviderKind): Promise<AIConfigView> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<AIConfigView>("clear_provider_api_key", { provider });
}

export async function listProviderModels(
  input: ListModelsInput
): Promise<string[]> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Run inside the Tauri desktop app (`npm run tauri dev`) to fetch live models from your provider."
    );
  }
  return invoke<string[]>("list_provider_models", { input });
}

export async function testAIConnection(
  input: TestConnectionInput
): Promise<TestConnectionResult> {
  if (!isTauriRuntime()) {
    return {
      ok: false,
      latency_ms: 0,
      reply_preview: "",
      message: "Run inside the Tauri desktop app (`npm run tauri dev`) to test live API connections.",
    };
  }
  return invoke<TestConnectionResult>("test_ai_connection", { input });
}

export async function setCompactMode(compact: boolean): Promise<boolean> {
  if (!isTauriRuntime()) {
    return compact;
  }
  return invoke<boolean>("set_compact_mode", { compact });
}

export async function getCompactMode(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }
  return invoke<boolean>("get_compact_mode");
}

// Phase 2: Career Profile
export async function loadCareerProfile(): Promise<CareerProfile> {
  if (!isTauriRuntime()) {
    return {
      content: "# Career Profile\n\nLaunch via `npm run tauri dev` to load and save your full profile.",
      raw_notes: "",
      is_customized: false,
      updated_at: null,
    };
  }
  return invoke<CareerProfile>("load_career_profile");
}

export async function saveCareerProfile(
  input: SaveCareerInput
): Promise<CareerProfile> {
  if (!isTauriRuntime()) {
    throw new Error("Launch via `npm run tauri dev` to save your career profile.");
  }
  return invoke<CareerProfile>("save_career_profile", { input });
}

export async function getDefaultCareerTemplate(): Promise<string> {
  if (!isTauriRuntime()) {
    return "# Career Profile\n\n## Professional Summary\n- Role:\n";
  }
  return invoke<string>("get_default_career_template");
}

export async function extractPdfText(bytes: Uint8Array): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error("PDF extraction requires the desktop app (`npm run tauri dev`).");
  }
  return invoke<string>("extract_pdf_text", { bytes: Array.from(bytes) });
}

export async function organizeCareerWithAI(
  input: OrganizeCareerInput
): Promise<OrganizeCareerResult> {
  if (!isTauriRuntime()) {
    throw new Error("Run inside the desktop app (`npm run tauri dev`) to use AI structuring.");
  }
  return invoke<OrganizeCareerResult>("organize_career_with_ai", { input });
}

// Phase 2: Company & Role Research
export async function loadCompanyResearch(): Promise<CompanyResearchStore> {
  if (!isTauriRuntime()) {
    return { active_id: null, briefings: [] };
  }
  return invoke<CompanyResearchStore>("load_company_research");
}

export async function generateCompanyResearch(
  input: GenerateCompanyResearchInput
): Promise<GenerateCompanyResearchResult> {
  if (!isTauriRuntime()) {
    throw new Error("Run inside the desktop app (`npm run tauri dev`) to run web research.");
  }
  return invoke<GenerateCompanyResearchResult>("generate_company_research", { input });
}

export async function updateCompanyBriefing(
  input: UpdateBriefingInput
): Promise<CompanyResearchStore> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<CompanyResearchStore>("update_company_briefing", { input });
}

export async function setActiveCompanyBriefing(
  id: string | null
): Promise<CompanyResearchStore> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<CompanyResearchStore>("set_active_company_briefing", { id });
}

export async function deleteCompanyBriefing(
  id: string
): Promise<CompanyResearchStore> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<CompanyResearchStore>("delete_company_briefing", { id });
}

export function downloadMarkdownFile(filename: string, content: string): void {
  const safeName = filename.endsWith(".md") ? filename : `${filename}.md`;
  const blob = new Blob([content], { type: "text/markdown;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = safeName;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

// Phase 3: Audio & Live Interview
export async function listAudioDevices(): Promise<AudioDevicesSnapshot> {
  if (!isTauriRuntime()) {
    return {
      system_outputs: [],
      microphones: [],
      backend_note: "Run inside the desktop app (`npm run tauri dev`) to discover audio devices.",
    };
  }
  return invoke<AudioDevicesSnapshot>("list_audio_devices");
}

export async function startAudioTest(
  systemDeviceId: string | null,
  micDeviceId: string | null
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke("start_audio_test", {
    input: {
      system_device_id: systemDeviceId,
      mic_device_id: micDeviceId,
    },
  });
}

export async function stopAudioTest(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke("stop_audio_test");
}

export async function startInterviewSession(
  config: InterviewSessionConfig
): Promise<void> {
  if (!isTauriRuntime()) {
    throw new Error("Launch via `npm run tauri dev` to start a live interview session.");
  }
  return invoke("start_interview_session", { config });
}

export async function pauseInterviewSession(paused: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return paused;
  return invoke<boolean>("pause_interview_session", { paused });
}

export async function stopInterviewSession(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke("stop_interview_session");
}

export async function updateInterviewPreferences(input: {
  mode: InterviewMode;
  style: AnswerStyle;
  language: string;
  auto_assist: boolean;
}): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke("update_interview_preferences", { input });
}

export async function askManualInterviewQuestion(
  question: string
): Promise<CoachingCard> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<CoachingCard>("ask_manual_interview_question", { question });
}

export async function triggerInterviewAnswerNow(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke("trigger_interview_answer_now");
}

export async function refineInterviewAnswer(
  action: RefineAction
): Promise<CoachingCard> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<CoachingCard>("refine_interview_answer", { action });
}

export async function onAudioLevels(
  handler: (payload: AudioLevelsEvent) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<AudioLevelsEvent>("audio-levels", (e) => handler(e.payload));
}

export async function onInterviewTranscript(
  handler: (payload: TranscriptEntry) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<TranscriptEntry>("interview-transcript", (e) => handler(e.payload));
}

export async function onCoachingCard(
  handler: (payload: CoachingCard) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<CoachingCard>("interview-coaching-card", (e) => handler(e.payload));
}

export async function onCoachingStatus(
  handler: (payload: CoachingStatusEvent) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<CoachingStatusEvent>("interview-coaching-status", (e) =>
    handler(e.payload)
  );
}

// Phase 4: Speech-to-Text Engine & Local Whisper
export async function saveSttConfig(
  sttEngine: SttEngine,
  localWhisperModel: string
): Promise<AIConfigView> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<AIConfigView>("save_stt_config", {
    input: {
      stt_engine: sttEngine,
      local_whisper_model: localWhisperModel,
    },
  });
}

export async function listWhisperModels(): Promise<WhisperModelStatus[]> {
  if (!isTauriRuntime()) {
    return [
      {
        id: "tiny",
        name: "Whisper Tiny",
        size_label: "~75 MB",
        description: "Fastest & lightest — ideal for older laptops.",
        recommended: false,
        downloaded: false,
        size_bytes: null,
      },
      {
        id: "base",
        name: "Whisper Base",
        size_label: "~148 MB",
        description: "Recommended — great balance of speed and multilingual accuracy.",
        recommended: true,
        downloaded: false,
        size_bytes: null,
      },
      {
        id: "small",
        name: "Whisper Small",
        size_label: "~488 MB",
        description: "Higher accuracy for technical terminology and accents.",
        recommended: false,
        downloaded: false,
        size_bytes: null,
      },
    ];
  }
  return invoke<WhisperModelStatus[]>("list_whisper_models");
}

export async function downloadWhisperModel(
  modelId: string
): Promise<WhisperModelStatus[]> {
  if (!isTauriRuntime()) {
    throw new Error("Run inside the desktop app (`npm run tauri dev`) to download models.");
  }
  return invoke<WhisperModelStatus[]>("download_whisper_model", { modelId });
}

export async function deleteWhisperModel(
  modelId: string
): Promise<WhisperModelStatus[]> {
  if (!isTauriRuntime()) {
    throw new Error("Desktop runtime not detected.");
  }
  return invoke<WhisperModelStatus[]>("delete_whisper_model", { modelId });
}

export async function onWhisperDownloadProgress(
  handler: (payload: WhisperDownloadProgress) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<WhisperDownloadProgress>("whisper-download-progress", (e) =>
    handler(e.payload)
  );
}

const BROWSER_FALLBACK_CATALOG: ProviderMetadata[] = [
  {
    id: "gemini",
    name: "Google Gemini",
    tagline: "Best all-in-one option with a generous free tier",
    audio_support: "native_audio",
    audio_note: "Native audio + text with 1 single API key (no extra transcription tool needed)",
    requires_api_key: true,
    supports_custom_base_url: false,
    default_base_url: null,
    default_model: "gemini-3.5-flash-lite",
    recommended_models: ["gemini-3.5-flash-lite", "gemini-3.5-flash", "gemini-3.1-flash-lite"],
    key_url: "https://aistudio.google.com/apikey",
    key_instructions:
      "Open Google AI Studio, sign in with your Google account, and click 'Create API key'. Free tier works out of the box.",
  },
  {
    id: "openai",
    name: "OpenAI",
    tagline: "GPT models + Whisper transcription on the same account",
    audio_support: "same_key_transcription",
    audio_note: "Uses your OpenAI key for both chat assistance and audio transcription",
    requires_api_key: true,
    supports_custom_base_url: false,
    default_base_url: null,
    default_model: "gpt-4o-mini",
    recommended_models: ["gpt-4o-mini", "gpt-4o", "gpt-4.1-mini"],
    key_url: "https://platform.openai.com/api-keys",
    key_instructions: "Create a secret key in the OpenAI Platform dashboard.",
  },
  {
    id: "groq",
    name: "Groq",
    tagline: "Ultra-low latency inference with fast Whisper support",
    audio_support: "same_key_transcription",
    audio_note: "Uses your Groq key for ultra-fast LLM responses and Whisper transcription",
    requires_api_key: true,
    supports_custom_base_url: false,
    default_base_url: null,
    default_model: "llama-3.3-70b-versatile",
    recommended_models: ["llama-3.3-70b-versatile", "llama-3.1-8b-instant"],
    key_url: "https://console.groq.com/keys",
    key_instructions: "Sign in to GroqCloud Console and create a free API key.",
  },
  {
    id: "anthropic",
    name: "Anthropic Claude",
    tagline: "Strong reasoning and nuanced interview coaching",
    audio_support: "text_only",
    audio_note: "Text-only model: live audio will pair with local Whisper or a transcription key in Phase 3",
    requires_api_key: true,
    supports_custom_base_url: false,
    default_base_url: null,
    default_model: "claude-sonnet-4-20250514",
    recommended_models: ["claude-sonnet-4-20250514", "claude-3-5-haiku-latest"],
    key_url: "https://console.anthropic.com/settings/keys",
    key_instructions: "Generate an API key from the Anthropic Console.",
  },
  {
    id: "openai_compatible",
    name: "OpenAI-Compatible / Local",
    tagline: "Ollama, LM Studio, OpenRouter, DeepSeek, or custom endpoints",
    audio_support: "text_only",
    audio_note: "Connect any local or cloud OpenAI-compatible server (API key optional for local models)",
    requires_api_key: false,
    supports_custom_base_url: true,
    default_base_url: "http://localhost:11434/v1",
    default_model: "llama3.2",
    recommended_models: ["llama3.2", "qwen2.5:7b", "deepseek-chat", "openai/gpt-4o-mini"],
    key_url: "https://openrouter.ai/keys",
    key_instructions:
      "For local Ollama use http://localhost:11434/v1 (no API key needed). For OpenRouter use https://openrouter.ai/api/v1 with your key.",
  },
];

const BROWSER_FALLBACK_CONFIG: AIConfigView = {
  active_provider: "gemini",
  storage_backend: "browser_preview",
  stt_engine: "provider_auto",
  local_whisper_model: "base",
  providers: {
    gemini: {
      provider: "gemini",
      model: "gemini-3.5-flash-lite",
      base_url: null,
      has_api_key: false,
      masked_api_key: null,
      verified: false,
    },
    openai: {
      provider: "openai",
      model: "gpt-4o-mini",
      base_url: null,
      has_api_key: false,
      masked_api_key: null,
      verified: false,
    },
    groq: {
      provider: "groq",
      model: "llama-3.3-70b-versatile",
      base_url: null,
      has_api_key: false,
      masked_api_key: null,
      verified: false,
    },
    anthropic: {
      provider: "anthropic",
      model: "claude-sonnet-4-20250514",
      base_url: null,
      has_api_key: false,
      masked_api_key: null,
      verified: false,
    },
    openai_compatible: {
      provider: "openai_compatible",
      model: "llama3.2",
      base_url: "http://localhost:11434/v1",
      has_api_key: false,
      masked_api_key: null,
      verified: false,
    },
  },
};
