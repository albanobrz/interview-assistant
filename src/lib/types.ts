export type ProviderKind =
  | "gemini"
  | "openai"
  | "groq"
  | "anthropic"
  | "openai_compatible";

export type AudioSupport =
  | "native_audio"
  | "same_key_transcription"
  | "text_only";

export interface ProviderMetadata {
  id: ProviderKind;
  name: string;
  tagline: string;
  audio_support: AudioSupport;
  audio_note: string;
  requires_api_key: boolean;
  supports_custom_base_url: boolean;
  default_base_url: string | null;
  default_model: string;
  recommended_models: string[];
  key_url: string | null;
  key_instructions: string;
}

export interface ProviderConfigView {
  provider: ProviderKind;
  model: string;
  base_url: string | null;
  has_api_key: boolean;
  masked_api_key: string | null;
  verified: boolean;
}

export type SttEngine =
  | "provider_auto"
  | "local_whisper"
  | "groq_whisper"
  | "openai_whisper";

export interface WhisperModelStatus {
  id: string;
  name: string;
  size_label: string;
  description: string;
  recommended: boolean;
  downloaded: boolean;
  size_bytes: number | null;
}

export interface WhisperDownloadProgress {
  model_id: string;
  downloaded_bytes: number;
  total_bytes: number;
  percent: number;
  status: "downloading" | "done" | "error";
}

export interface AIConfigView {
  active_provider: ProviderKind;
  storage_backend: string;
  stt_engine: SttEngine;
  local_whisper_model: string;
  providers: Record<ProviderKind, ProviderConfigView>;
}

export interface SaveAIConfigInput {
  active_provider: ProviderKind;
  model: string;
  base_url: string | null;
  api_key: string | null;
}

export interface TestConnectionInput {
  provider: ProviderKind;
  model: string;
  base_url: string | null;
  api_key: string | null;
}

export interface ListModelsInput {
  provider: ProviderKind;
  base_url: string | null;
  api_key: string | null;
}

export interface TestConnectionResult {
  ok: boolean;
  latency_ms: number;
  reply_preview: string;
  message: string;
}

export type NavTab = "ai_setup" | "career" | "company" | "interview";

export interface CareerProfile {
  content: string;
  raw_notes: string;
  is_customized: boolean;
  updated_at: string | null;
}

export interface SaveCareerInput {
  content: string;
  raw_notes: string;
}

export interface OrganizeCareerInput {
  raw_notes: string;
  existing_content: string | null;
  language: string;
}

export interface OrganizeCareerResult {
  structured_markdown: string;
  latency_ms: number;
}

export interface ResearchSource {
  title: string;
  url: string;
  fetched: boolean;
}

export interface CompanyBriefing {
  id: string;
  company_name: string;
  target_role: string;
  company_url: string | null;
  job_description: string | null;
  language: string;
  briefing_markdown: string;
  sources: ResearchSource[];
  created_at: string;
  updated_at: string;
}

export interface CompanyResearchStore {
  active_id: string | null;
  briefings: CompanyBriefing[];
}

export interface GenerateCompanyResearchInput {
  company_name: string;
  target_role: string;
  company_url: string | null;
  job_description: string | null;
  language: string;
}

export interface GenerateCompanyResearchResult {
  briefing: CompanyBriefing;
  store: CompanyResearchStore;
  latency_ms: number;
}

export interface UpdateBriefingInput {
  id: string;
  company_name: string;
  target_role: string;
  briefing_markdown: string;
}

// Phase 3: Audio & Live Interview
export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
  is_loopback: boolean;
}

export interface AudioDevicesSnapshot {
  system_outputs: AudioDeviceInfo[];
  microphones: AudioDeviceInfo[];
  backend_note: string;
}

export interface AudioLevelsEvent {
  system_level: number;
  mic_level: number;
}

export type InterviewMode = "hr" | "technical" | "mixed";
export type AnswerStyle = "bullets" | "detailed";
export type Speaker = "interviewer" | "candidate";
export type RefineAction = "shorter" | "star_format" | "deeper_technical";

export interface InterviewSessionConfig {
  mode: InterviewMode;
  style: AnswerStyle;
  language: string;
  company_id: string | null;
  system_device_id: string | null;
  mic_device_id: string | null;
  capture_system: boolean;
  capture_mic: boolean;
  auto_assist: boolean;
  vad_sensitivity: "sensitive" | "balanced" | "noisy_room";
}

export interface TranscriptEntry {
  id: string;
  speaker: Speaker;
  text: string;
  timestamp: string;
}

export interface CoachingCard {
  id: string;
  trigger_text: string;
  answer_markdown: string;
  mode: InterviewMode;
  style: AnswerStyle;
  latency_ms: number;
  timestamp: string;
}

export interface CoachingStatusEvent {
  state: "idle" | "transcribing" | "thinking" | "error";
  message: string | null;
}
