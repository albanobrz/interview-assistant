import { useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  Eye,
  EyeOff,
  HelpCircle,
  KeyRound,
  Loader2,
  Mic,
  RefreshCw,
  Save,
  Server,
  Trash2,
  Zap,
} from "lucide-react";
import {
  openExternalUrl,
  isTauriRuntime,
  listProviderModels,
  onWhisperDownloadProgress,
} from "../lib/tauri";
import type {
  AudioSupport,
  ProviderKind,
  SttEngine,
  TestConnectionResult,
  WhisperDownloadProgress,
} from "../lib/types";
import { useAppStore } from "../stores/appStore";

const COMPAT_PRESETS = [
  { label: "Ollama (Local)", url: "http://localhost:11434/v1", model: "llama3.2" },
  { label: "LM Studio", url: "http://localhost:1234/v1", model: "local-model" },
  { label: "OpenRouter", url: "https://openrouter.ai/api/v1", model: "openai/gpt-4o-mini" },
  { label: "DeepSeek", url: "https://api.deepseek.com/v1", model: "deepseek-chat" },
];

function AudioBadge({ support }: { support: AudioSupport }) {
  if (support === "native_audio") {
    return (
      <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300 ring-1 ring-emerald-500/25">
        <Mic className="h-2.5 w-2.5" />
        Native Audio + Text
      </span>
    );
  }
  if (support === "same_key_transcription") {
    return (
      <span className="inline-flex items-center gap-1 rounded-full bg-sky-500/15 px-2 py-0.5 text-[10px] font-medium text-sky-300 ring-1 ring-sky-500/25">
        <Mic className="h-2.5 w-2.5" />
        Same-Key Audio
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-300 ring-1 ring-amber-500/25">
      Text Only
    </span>
  );
}

export function SetupAI() {
  const {
    catalog,
    aiConfig,
    whisperModels,
    compactMode,
    saveConfig,
    clearApiKey,
    testConnection,
    saveStt,
    downloadModel,
    deleteModel,
  } = useAppStore();

  const [selectedProvider, setSelectedProvider] = useState<ProviderKind>("gemini");
  const [model, setModel] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [showHelp, setShowHelp] = useState(false);

  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [fetchingModels, setFetchingModels] = useState(false);
  const [fetchedModels, setFetchedModels] = useState<string[]>([]);
  const [saveNotice, setSaveNotice] = useState<string | null>(null);
  const [formError, setFormError] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<TestConnectionResult | null>(null);

  // Local Whisper / STT state
  const [downloadingModelId, setDownloadingModelId] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] =
    useState<WhisperDownloadProgress | null>(null);
  const [sttMessage, setSttMessage] = useState<string | null>(null);
  const [sttError, setSttError] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void (async () => {
      unlisten = await onWhisperDownloadProgress((progress) => {
        setDownloadProgress(progress);
        if (progress.status === "done" || progress.status === "error") {
          setDownloadingModelId(null);
        }
      });
    })();
    return () => unlisten?.();
  }, []);

  const hydratedProviderRef = useRef<ProviderKind | null>(null);

  // Sync initial selected provider once when aiConfig first loads
  useEffect(() => {
    if (aiConfig && hydratedProviderRef.current === null) {
      setSelectedProvider(aiConfig.active_provider);
    }
  }, [aiConfig]);

  // Populate form fields ONLY when switching providers (not on save/test config refreshes)
  useEffect(() => {
    if (!aiConfig) return;
    if (hydratedProviderRef.current === selectedProvider) return;
    hydratedProviderRef.current = selectedProvider;

    const saved = aiConfig.providers[selectedProvider];
    const meta = catalog.find((p) => p.id === selectedProvider);
    setModel(saved?.model || meta?.default_model || "");
    setBaseUrl(saved?.base_url ?? meta?.default_base_url ?? "");
    setApiKeyInput("");
    setShowKey(false);
    setFetchedModels([]);
    setTestResult(null);
    setSaveNotice(null);
    setFormError(null);
  }, [selectedProvider, aiConfig, catalog]);

  const activeMeta = catalog.find((p) => p.id === selectedProvider);
  const savedProviderState = aiConfig?.providers[selectedProvider];

  async function handleSave() {
    setFormError(null);
    setSaveNotice(null);
    setSaving(true);
    try {
      await saveConfig({
        active_provider: selectedProvider,
        model: model.trim(),
        base_url: activeMeta?.supports_custom_base_url ? baseUrl.trim() || null : null,
        api_key: apiKeyInput.trim() ? apiKeyInput.trim() : null,
      });
      setApiKeyInput("");
      setSaveNotice(
        `${activeMeta?.name ?? "Provider"} saved as your active AI provider.`
      );
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleTest() {
    setFormError(null);
    setSaveNotice(null);
    setTestResult(null);
    setTesting(true);
    try {
      const result = await testConnection({
        provider: selectedProvider,
        model: model.trim(),
        base_url: activeMeta?.supports_custom_base_url ? baseUrl.trim() || null : null,
        api_key: apiKeyInput.trim() ? apiKeyInput.trim() : null,
      });
      setTestResult(result);
      if (result.ok) {
        setApiKeyInput("");
      }
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  }

  async function handleFetchModels() {
    setFormError(null);
    setSaveNotice(null);
    setFetchingModels(true);
    try {
      const models = await listProviderModels({
        provider: selectedProvider,
        base_url: activeMeta?.supports_custom_base_url ? baseUrl.trim() || null : null,
        api_key: apiKeyInput.trim() ? apiKeyInput.trim() : null,
      });
      setFetchedModels(models);
      if (models.length === 0) {
        setFormError("No compatible models were returned for this account.");
      } else {
        setSaveNotice(`Loaded ${models.length} available models from ${activeMeta?.name}.`);
      }
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setFetchingModels(false);
    }
  }

  async function handleClearKey() {
    setFormError(null);
    setSaveNotice(null);
    try {
      await clearApiKey(selectedProvider);
      setApiKeyInput("");
      setTestResult(null);
      setSaveNotice("Stored API key removed.");
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleSelectSttEngine(engine: SttEngine, whisperModel?: string) {
    setSttError(null);
    setSttMessage(null);
    try {
      const targetModel = whisperModel ?? aiConfig?.local_whisper_model ?? "base";
      await saveStt(engine, targetModel);
      setSttMessage("Speech-to-Text engine updated.");
    } catch (err) {
      setSttError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDownloadWhisper(modelId: string) {
    setSttError(null);
    setSttMessage(null);
    setDownloadingModelId(modelId);
    setDownloadProgress({
      model_id: modelId,
      downloaded_bytes: 0,
      total_bytes: 0,
      percent: 0,
      status: "downloading",
    });
    try {
      await downloadModel(modelId);
      await saveStt("local_whisper", modelId);
      setSttMessage(
        `Whisper '${modelId}' downloaded and selected for offline Local Whisper.`
      );
    } catch (err) {
      setSttError(err instanceof Error ? err.message : String(err));
    } finally {
      setDownloadingModelId(null);
    }
  }

  async function handleDeleteWhisper(modelId: string) {
    setSttError(null);
    setSttMessage(null);
    try {
      await deleteModel(modelId);
      setSttMessage(`Removed Whisper '${modelId}' model from disk.`);
    } catch (err) {
      setSttError(err instanceof Error ? err.message : String(err));
    }
  }

  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-8">
      {!isTauriRuntime() && (
        <div className="flex items-start gap-2.5 rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-xs text-amber-200">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
          <div>
            <p className="font-medium">Browser preview mode</p>
            <p className="mt-0.5 text-amber-200/80">
              Start the desktop app with <code className="rounded bg-slate-900 px-1.5 py-0.5">npm run tauri dev</code> to store keys securely and test live provider connections.
            </p>
          </div>
        </div>
      )}

      {/* Step 1: Choose Provider */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold text-white">
              1. Choose your AI provider
            </h3>
            <p className="text-xs text-slate-400">
              Your credentials never leave your computer — requests go directly to the provider you choose.
            </p>
          </div>
        </div>

        <div
          className={`grid gap-3 ${
            compactMode ? "grid-cols-1" : "grid-cols-1 sm:grid-cols-2 lg:grid-cols-3"
          }`}
        >
          {catalog.map((provider) => {
            const isSelected = selectedProvider === provider.id;
            const pState = aiConfig?.providers[provider.id];
            const isActiveSaved = aiConfig?.active_provider === provider.id;

            return (
              <button
                key={provider.id}
                type="button"
                onClick={() => setSelectedProvider(provider.id)}
                className={`flex flex-col justify-between rounded-xl border p-4 text-left transition ${
                  isSelected
                    ? "border-indigo-500 bg-indigo-500/10 shadow-md shadow-indigo-500/10"
                    : "border-slate-800 bg-slate-900/60 hover:border-slate-700 hover:bg-slate-900"
                }`}
              >
                <div className="space-y-2">
                  <div className="flex items-start justify-between gap-2">
                    <span className="text-sm font-semibold text-white">
                      {provider.name}
                    </span>
                    <div className="flex items-center gap-1">
                      {isActiveSaved && (
                        <span className="rounded-full bg-indigo-500/20 px-2 py-0.5 text-[10px] font-medium text-indigo-300">
                          Active
                        </span>
                      )}
                      {pState?.verified && (
                        <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                      )}
                    </div>
                  </div>
                  <p className="text-xs leading-relaxed text-slate-400">
                    {provider.tagline}
                  </p>
                </div>

                <div className="mt-3 pt-2">
                  <AudioBadge support={provider.audio_support} />
                </div>
              </button>
            );
          })}
        </div>
      </section>

      {/* Step 2: Configure Selected Provider */}
      {activeMeta && (
        <section className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-5">
          <div className="flex flex-wrap items-start justify-between gap-3 border-b border-slate-800/80 pb-4">
            <div>
              <h3 className="text-sm font-semibold text-white">
                2. Configure {activeMeta.name}
              </h3>
              <p className="mt-0.5 text-xs text-slate-400">
                {activeMeta.audio_note}
              </p>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setShowHelp((prev) => !prev)}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700/80 bg-slate-950/60 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
              >
                <HelpCircle className="h-3.5 w-3.5 text-indigo-400" />
                <span>How to get a key</span>
              </button>
              {activeMeta.key_url && (
                <button
                  type="button"
                  onClick={() => openExternalUrl(activeMeta.key_url!)}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-slate-800 px-2.5 py-1.5 text-xs font-medium text-indigo-300 hover:bg-slate-700 hover:text-indigo-200"
                >
                  <span>Open Portal</span>
                  <ExternalLink className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          </div>

          {showHelp && (
            <div className="rounded-xl border border-indigo-500/25 bg-indigo-500/10 p-3.5 text-xs leading-relaxed text-indigo-100">
              {activeMeta.key_instructions}
            </div>
          )}

          {/* Custom Base URL (OpenAI-Compatible / Local) */}
          {activeMeta.supports_custom_base_url && (
            <div className="space-y-2">
              <label className="flex items-center gap-1.5 text-xs font-medium text-slate-300">
                <Server className="h-3.5 w-3.5 text-slate-400" />
                Endpoint Base URL
              </label>
              <input
                type="text"
                value={baseUrl}
                onChange={(e) => setBaseUrl(e.target.value)}
                placeholder="http://localhost:11434/v1"
                className="w-full rounded-xl border border-slate-700/80 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
              />
              <div className="flex flex-wrap gap-1.5">
                {COMPAT_PRESETS.map((preset) => (
                  <button
                    key={preset.label}
                    type="button"
                    onClick={() => {
                      setBaseUrl(preset.url);
                      setModel(preset.model);
                    }}
                    className="rounded-lg border border-slate-800 bg-slate-950/70 px-2.5 py-1 text-[11px] text-slate-300 transition hover:border-indigo-500/50 hover:text-white"
                  >
                    {preset.label}
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* API Key Input */}
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <label className="flex items-center gap-1.5 text-xs font-medium text-slate-300">
                <KeyRound className="h-3.5 w-3.5 text-slate-400" />
                API Key{" "}
                {!activeMeta.requires_api_key && (
                  <span className="font-normal text-slate-500">(optional for local models)</span>
                )}
              </label>

              {savedProviderState?.has_api_key && (
                <div className="flex items-center gap-2">
                  <span className="rounded-md bg-emerald-500/10 px-2 py-0.5 font-mono text-[11px] text-emerald-300">
                    Saved: {savedProviderState.masked_api_key}
                  </span>
                  <button
                    type="button"
                    onClick={handleClearKey}
                    className="inline-flex items-center gap-1 text-[11px] text-rose-400 hover:text-rose-300"
                    title="Remove stored key"
                  >
                    <Trash2 className="h-3 w-3" />
                    Remove
                  </button>
                </div>
              )}
            </div>

            <div className="relative">
              <input
                type={showKey ? "text" : "password"}
                value={apiKeyInput}
                onChange={(e) => setApiKeyInput(e.target.value)}
                placeholder={
                  savedProviderState?.has_api_key
                    ? "Leave empty to keep your saved key, or paste a new one"
                    : activeMeta.requires_api_key
                    ? "Paste your API key here..."
                    : "Optional API key (leave empty for Ollama / LM Studio)"
                }
                className="w-full rounded-xl border border-slate-700/80 bg-slate-950 py-2.5 pr-10 pl-3.5 text-sm text-white placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
              />
              <button
                type="button"
                onClick={() => setShowKey((s) => !s)}
                className="absolute top-1/2 right-3 -translate-y-1/2 text-slate-400 hover:text-slate-200"
                title={showKey ? "Hide key" : "Show key"}
              >
                {showKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </button>
            </div>
          </div>

          {/* Model Selection */}
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <label className="text-xs font-medium text-slate-300">
                Model Name
              </label>
              <button
                type="button"
                onClick={handleFetchModels}
                disabled={fetchingModels}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700/80 bg-slate-950/70 px-2.5 py-1 text-[11px] font-medium text-indigo-300 transition hover:border-indigo-500/60 hover:text-indigo-200 disabled:opacity-50"
                title="Query your connected provider for the exact models available on your key"
              >
                <RefreshCw
                  className={`h-3 w-3 ${fetchingModels ? "animate-spin" : ""}`}
                />
                <span>{fetchingModels ? "Fetching..." : "Fetch Live Models"}</span>
              </button>
            </div>
            <input
              type="text"
              value={model}
              onChange={(e) => setModel(e.target.value)}
              placeholder={activeMeta.default_model}
              className="w-full rounded-xl border border-slate-700/80 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
            />
            {fetchedModels.length > 0 ? (
              <div className="space-y-1.5">
                <p className="text-[11px] text-emerald-300/90">
                  Available on your key ({fetchedModels.length}) — click to select:
                </p>
                <div className="flex max-h-32 flex-wrap gap-1.5 overflow-y-auto rounded-xl border border-slate-800 bg-slate-950/60 p-2">
                  {fetchedModels.map((liveModel) => (
                    <button
                      key={liveModel}
                      type="button"
                      onClick={() => setModel(liveModel)}
                      className={`rounded-lg px-2.5 py-1 text-[11px] transition ${
                        model === liveModel
                          ? "bg-indigo-600/30 text-indigo-100 ring-1 ring-indigo-500/50"
                          : "border border-slate-800 bg-slate-900/80 text-slate-300 hover:border-slate-700 hover:text-white"
                      }`}
                    >
                      {liveModel}
                    </button>
                  ))}
                </div>
              </div>
            ) : (
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="text-[11px] text-slate-500">Recommended:</span>
                {activeMeta.recommended_models.map((presetModel) => (
                  <button
                    key={presetModel}
                    type="button"
                    onClick={() => setModel(presetModel)}
                    className={`rounded-lg px-2.5 py-1 text-[11px] transition ${
                      model === presetModel
                        ? "bg-indigo-600/25 text-indigo-200 ring-1 ring-indigo-500/40"
                        : "border border-slate-800 bg-slate-950/70 text-slate-300 hover:border-slate-700 hover:text-white"
                    }`}
                  >
                    {presetModel}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Feedback Banners */}
          {formError && (
            <div className="flex items-start gap-2 rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-3 text-xs text-rose-200">
              <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
              <span>{formError}</span>
            </div>
          )}

          {saveNotice && (
            <div className="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3.5 py-2.5 text-xs text-emerald-200">
              <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
              <span>{saveNotice}</span>
            </div>
          )}

          {testResult && (
            <div
              className={`rounded-xl border px-4 py-3 text-xs ${
                testResult.ok
                  ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-200"
                  : "border-rose-500/30 bg-rose-500/10 text-rose-200"
              }`}
            >
              <div className="flex items-center gap-2 font-medium">
                {testResult.ok ? (
                  <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                ) : (
                  <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
                )}
                <span>{testResult.message}</span>
              </div>
              {testResult.reply_preview && (
                <p className="mt-1.5 rounded-lg bg-slate-950/60 px-2.5 py-1.5 font-mono text-[11px] text-slate-300">
                  Model reply: "{testResult.reply_preview}"
                </p>
              )}
            </div>
          )}

          {/* Actions */}
          <div className="flex flex-wrap items-center justify-end gap-2.5 pt-2">
            <button
              type="button"
              onClick={handleTest}
              disabled={testing || saving}
              className="inline-flex items-center gap-2 rounded-xl border border-slate-700 bg-slate-950 px-4 py-2.5 text-xs font-semibold text-slate-200 transition hover:border-indigo-500/60 hover:bg-slate-900 hover:text-white disabled:opacity-50"
            >
              {testing ? (
                <Loader2 className="h-4 w-4 animate-spin text-indigo-400" />
              ) : (
                <Zap className="h-4 w-4 text-amber-400" />
              )}
              <span>{testing ? "Testing..." : "Test Connection"}</span>
            </button>

            <button
              type="button"
              onClick={handleSave}
              disabled={saving || testing}
              className="inline-flex items-center gap-2 rounded-xl bg-indigo-600 px-4 py-2.5 text-xs font-semibold text-white shadow-sm shadow-indigo-500/25 transition hover:bg-indigo-500 disabled:opacity-50"
            >
              {saving ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Save className="h-4 w-4" />
              )}
              <span>{saving ? "Saving..." : "Save & Set Active"}</span>
            </button>
          </div>
        </section>
      )}

      {/* Step 3: Live Audio Speech-to-Text Engine & Local Whisper */}
      {aiConfig && (
        <section className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-4">
          <div className="border-b border-slate-800/80 pb-3.5">
            <h3 className="flex items-center gap-2 text-sm font-semibold text-white">
              <Mic className="h-4 w-4 text-indigo-400" />
              <span>3. Live Audio Speech-to-Text Engine</span>
            </h3>
            <p className="mt-0.5 text-xs text-slate-400">
              Choose how your interview audio is transcribed. Keep{" "}
              <span className="text-slate-200">Auto</span> for Gemini / OpenAI / Groq, or switch to{" "}
              <span className="text-emerald-300">Local Whisper (100% free & offline)</span> to use live audio with Claude, Ollama, or any text-only model.
            </p>
          </div>

          <div
            className={`grid gap-2.5 ${
              compactMode ? "grid-cols-1" : "grid-cols-1 sm:grid-cols-2 lg:grid-cols-4"
            }`}
          >
            {(
              [
                {
                  id: "provider_auto" as SttEngine,
                  title: "Auto (Active AI)",
                  desc: "Uses Gemini native audio, OpenAI, or Groq automatically",
                },
                {
                  id: "local_whisper" as SttEngine,
                  title: "Local Whisper (Offline)",
                  desc: "Free on-device transcription — works with Claude & Ollama",
                },
                {
                  id: "groq_whisper" as SttEngine,
                  title: "Groq Whisper API",
                  desc: "Pairs any AI with your saved Groq key (ultra-fast)",
                },
                {
                  id: "openai_whisper" as SttEngine,
                  title: "OpenAI Whisper API",
                  desc: "Pairs any AI with your saved OpenAI key",
                },
              ] as const
            ).map((opt) => {
              const active = aiConfig.stt_engine === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => handleSelectSttEngine(opt.id)}
                  className={`rounded-xl border p-3.5 text-left transition ${
                    active
                      ? "border-indigo-500 bg-indigo-500/15 text-white"
                      : "border-slate-800 bg-slate-950/60 text-slate-300 hover:border-slate-700"
                  }`}
                >
                  <p className="text-xs font-semibold">{opt.title}</p>
                  <p className="mt-1 text-[11px] leading-snug text-slate-400">
                    {opt.desc}
                  </p>
                </button>
              );
            })}
          </div>

          {sttError && (
            <div className="flex items-start gap-2 rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2.5 text-xs text-rose-200">
              <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
              <span>{sttError}</span>
            </div>
          )}

          {sttMessage && (
            <div className="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-3.5 py-2 text-xs text-emerald-200">
              <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
              <span>{sttMessage}</span>
            </div>
          )}

          {aiConfig.stt_engine === "local_whisper" && (
            <div className="space-y-3 rounded-xl border border-slate-800 bg-slate-950/70 p-4">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Cpu className="h-4 w-4 text-emerald-400" />
                  <span className="text-xs font-semibold text-white">
                    Local Whisper Models (GGML — Downloaded Once)
                  </span>
                </div>
                <span className="text-[11px] text-slate-500">
                  Active: <strong className="text-indigo-300">{aiConfig.local_whisper_model}</strong>
                </span>
              </div>

              <div className="space-y-2.5">
                {whisperModels.map((wm) => {
                  const isSelected = aiConfig.local_whisper_model === wm.id;
                  const isDownloading = downloadingModelId === wm.id;
                  const pct =
                    isDownloading && downloadProgress?.model_id === wm.id
                      ? downloadProgress.percent
                      : 0;

                  return (
                    <div
                      key={wm.id}
                      className={`rounded-xl border p-3.5 transition ${
                        isSelected && wm.downloaded
                          ? "border-emerald-500/40 bg-emerald-500/5"
                          : "border-slate-800 bg-slate-900/70"
                      }`}
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-xs font-semibold text-white">
                              {wm.name}
                            </span>
                            <span className="rounded-md bg-slate-800 px-1.5 py-0.5 font-mono text-[10px] text-slate-300">
                              {wm.size_label}
                            </span>
                            {wm.recommended && (
                              <span className="rounded-full bg-indigo-500/20 px-2 py-0.5 text-[10px] font-medium text-indigo-300">
                                Recommended
                              </span>
                            )}
                            {wm.downloaded && (
                              <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                                <CheckCircle2 className="h-3 w-3" />
                                Ready on Disk
                              </span>
                            )}
                          </div>
                          <p className="mt-0.5 text-[11px] text-slate-400">
                            {wm.description}
                          </p>
                        </div>

                        <div className="flex items-center gap-2">
                          {wm.downloaded ? (
                            <>
                              {!isSelected && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    handleSelectSttEngine("local_whisper", wm.id)
                                  }
                                  className="rounded-lg bg-indigo-600 px-3 py-1.5 text-[11px] font-semibold text-white hover:bg-indigo-500"
                                >
                                  Use Model
                                </button>
                              )}
                              <button
                                type="button"
                                onClick={() => handleDeleteWhisper(wm.id)}
                                className="inline-flex items-center gap-1 rounded-lg border border-rose-500/25 bg-rose-500/10 px-2.5 py-1.5 text-[11px] text-rose-300 hover:bg-rose-500/20"
                                title="Delete model from disk"
                              >
                                <Trash2 className="h-3 w-3" />
                                <span>Delete</span>
                              </button>
                            </>
                          ) : (
                            <button
                              type="button"
                              disabled={downloadingModelId !== null}
                              onClick={() => handleDownloadWhisper(wm.id)}
                              className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-1.5 text-[11px] font-semibold text-white transition hover:bg-indigo-500 disabled:opacity-50"
                            >
                              {isDownloading ? (
                                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                              ) : (
                                <Download className="h-3.5 w-3.5" />
                              )}
                              <span>
                                {isDownloading ? `Downloading ${pct}%` : "Download"}
                              </span>
                            </button>
                          )}
                        </div>
                      </div>

                      {isDownloading && (
                        <div className="mt-2.5 space-y-1">
                          <div className="h-1.5 w-full overflow-hidden rounded-full bg-slate-800">
                            <div
                              className="h-full rounded-full bg-indigo-500 transition-[width] duration-150"
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                          {downloadProgress && downloadProgress.total_bytes > 0 && (
                            <p className="text-[10px] text-slate-400">
                              {(downloadProgress.downloaded_bytes / 1_048_576).toFixed(1)} MB /{" "}
                              {(downloadProgress.total_bytes / 1_048_576).toFixed(1)} MB
                            </p>
                          )}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
