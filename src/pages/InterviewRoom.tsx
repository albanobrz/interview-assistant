import { useEffect, useState } from "react";
import {
  AlertCircle,
  BookOpen,
  Building2,
  CheckCircle2,
  Download,
  FileText,
  Headphones,
  Loader2,
  MessageSquare,
  Mic,
  Pause,
  Play,
  RefreshCw,
  Send,
  Sparkles,
  Square,
  Volume2,
  Wand2,
  Zap,
} from "lucide-react";
import { DarkSelect } from "../components/DarkSelect";
import { MarkdownView } from "../components/MarkdownView";
import {
  askManualInterviewQuestion,
  downloadMarkdownFile,
  listAudioDevices,
  onAudioLevels,
  onCoachingCard,
  onCoachingStatus,
  onInterviewTranscript,
  pauseInterviewSession,
  refineInterviewAnswer,
  startAudioTest,
  startInterviewSession,
  stopAudioTest,
  stopInterviewSession,
  triggerInterviewAnswerNow,
  updateInterviewPreferences,
} from "../lib/tauri";
import type {
  AnswerStyle,
  AudioDevicesSnapshot,
  CoachingCard,
  CoachingStatusEvent,
  InterviewMode,
  RefineAction,
  TranscriptEntry,
} from "../lib/types";
import { useAppStore } from "../stores/appStore";

const MODE_OPTIONS: { id: InterviewMode; label: string; desc: string }[] = [
  { id: "hr", label: "HR / Behavioral", desc: "Culture fit, soft skills & STAR stories" },
  { id: "technical", label: "Technical", desc: "Architecture, trade-offs & deep dives" },
  { id: "mixed", label: "Mixed", desc: "Adapts automatically to both" },
];

const STYLE_OPTIONS: { id: AnswerStyle; label: string; desc: string }[] = [
  { id: "bullets", label: "Bullet Points", desc: "Fast 2-second scan while speaking" },
  { id: "detailed", label: "Detailed Answer", desc: "Full structured spoken talking points" },
];

const LANGUAGES = ["Auto", "English", "Portuguese", "Spanish"];

function LevelBar({
  level,
  colorClass,
}: {
  level: number;
  colorClass: string;
}) {
  const pct = Math.min(100, Math.round(level * 100));
  return (
    <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800/90">
      <div
        className={`h-full rounded-full transition-[width] duration-75 ${colorClass}`}
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

function formatDuration(seconds: number): string {
  const m = Math.floor(seconds / 60)
    .toString()
    .padStart(2, "0");
  const s = (seconds % 60).toString().padStart(2, "0");
  return `${m}:${s}`;
}

export function InterviewRoom() {
  const {
    aiConfig,
    catalog,
    whisperModels,
    careerProfile,
    companyStore,
    compactMode,
    setActiveTab,
  } = useAppStore();

  // Setup preferences
  const [mode, setMode] = useState<InterviewMode>("mixed");
  const [style, setStyle] = useState<AnswerStyle>("bullets");
  const [language, setLanguage] = useState("Auto");
  const [selectedCompanyId, setSelectedCompanyId] = useState<string>("");
  const [autoAssist, setAutoAssist] = useState(true);
  const [vadSensitivity, setVadSensitivity] = useState<
    "sensitive" | "balanced" | "noisy_room"
  >("balanced");

  // Audio device state
  const [devices, setDevices] = useState<AudioDevicesSnapshot | null>(null);
  const [loadingDevices, setLoadingDevices] = useState(false);
  const [systemDeviceId, setSystemDeviceId] = useState<string>("");
  const [micDeviceId, setMicDeviceId] = useState<string>("");
  const [captureSystem, setCaptureSystem] = useState(true);
  const [captureMic, setCaptureMic] = useState(true);
  const [testingAudio, setTestingAudio] = useState(false);
  const [levels, setLevels] = useState({ system: 0, mic: 0 });

  // Live session state
  const [isLive, setIsLive] = useState(false);
  const [isPaused, setIsPaused] = useState(false);
  const [elapsedSec, setElapsedSec] = useState(0);
  const [liveTab, setLiveTab] = useState<"coaching" | "transcript" | "company">(
    "coaching"
  );
  const [transcript, setTranscript] = useState<TranscriptEntry[]>([]);
  const [cards, setCards] = useState<CoachingCard[]>([]);
  const [coachingStatus, setCoachingStatus] = useState<CoachingStatusEvent>({
    state: "idle",
    message: null,
  });

  // Manual input & errors
  const [manualQuestion, setManualQuestion] = useState("");
  const [sendingManual, setSendingManual] = useState(false);
  const [refining, setRefining] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const activeProviderMeta = catalog.find(
    (p) => p.id === aiConfig?.active_provider
  );
  const activeProviderCfg = aiConfig
    ? aiConfig.providers[aiConfig.active_provider]
    : null;
  const isAiReady = Boolean(
    activeProviderCfg &&
      (activeProviderCfg.verified ||
        activeProviderCfg.has_api_key ||
        !activeProviderMeta?.requires_api_key)
  );
  const sttEngine = aiConfig?.stt_engine ?? "provider_auto";
  const localWhisperModel = aiConfig?.local_whisper_model ?? "base";
  const localWhisperReady = whisperModels.some(
    (m) => m.id === localWhisperModel && m.downloaded
  );

  const audioTranscriptionAvailable =
    sttEngine === "local_whisper"
      ? localWhisperReady
      : sttEngine === "groq_whisper"
      ? Boolean(aiConfig?.providers.groq?.has_api_key)
      : sttEngine === "openai_whisper"
      ? Boolean(aiConfig?.providers.openai?.has_api_key)
      : activeProviderMeta?.audio_support !== "text_only";

  const sttLabel =
    sttEngine === "local_whisper"
      ? `Local Whisper (${localWhisperModel})`
      : sttEngine === "groq_whisper"
      ? "Groq Whisper"
      : sttEngine === "openai_whisper"
      ? "OpenAI Whisper"
      : activeProviderMeta?.audio_support === "native_audio"
      ? `${activeProviderMeta.name} Native Audio`
      : activeProviderMeta?.audio_support === "same_key_transcription"
      ? `${activeProviderMeta.name} Whisper`
      : "Manual Only (Text AI)";

  // Default company selection tracks active_id from Company Research
  useEffect(() => {
    if (companyStore.active_id && !selectedCompanyId) {
      setSelectedCompanyId(companyStore.active_id);
    } else if (
      selectedCompanyId &&
      !companyStore.briefings.some((b) => b.id === selectedCompanyId)
    ) {
      setSelectedCompanyId(companyStore.active_id ?? "");
    }
  }, [companyStore, selectedCompanyId]);

  const activeBriefing =
    companyStore.briefings.find((b) => b.id === selectedCompanyId) ?? null;

  // Discover audio devices on mount
  async function refreshDevices() {
    setLoadingDevices(true);
    setError(null);
    try {
      const snap = await listAudioDevices();
      setDevices(snap);
      if (snap.system_outputs.length > 0) {
        const def =
          snap.system_outputs.find((d) => d.is_default) ??
          snap.system_outputs[0];
        setSystemDeviceId((prev) =>
          snap.system_outputs.some((d) => d.id === prev) ? prev : def.id
        );
      }
      if (snap.microphones.length > 0) {
        const def =
          snap.microphones.find((d) => d.is_default) ?? snap.microphones[0];
        setMicDeviceId((prev) =>
          snap.microphones.some((d) => d.id === prev) ? prev : def.id
        );
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoadingDevices(false);
    }
  }

  useEffect(() => {
    void refreshDevices();
  }, []);

  // Subscribe to Tauri real-time events once
  useEffect(() => {
    let unlistenLevels: (() => void) | undefined;
    let unlistenTranscript: (() => void) | undefined;
    let unlistenCard: (() => void) | undefined;
    let unlistenStatus: (() => void) | undefined;

    void (async () => {
      unlistenLevels = await onAudioLevels((p) => {
        setLevels({ system: p.system_level, mic: p.mic_level });
      });
      unlistenTranscript = await onInterviewTranscript((entry) => {
        setTranscript((prev) => [...prev, entry]);
      });
      unlistenCard = await onCoachingCard((card) => {
        setCards((prev) => [card, ...prev]);
      });
      unlistenStatus = await onCoachingStatus((status) => {
        setCoachingStatus(status);
      });
    })();

    return () => {
      unlistenLevels?.();
      unlistenTranscript?.();
      unlistenCard?.();
      unlistenStatus?.();
      void stopAudioTest();
      void stopInterviewSession();
    };
  }, []);

  // Elapsed timer during live interview
  useEffect(() => {
    if (!isLive || isPaused) return;
    const id = window.setInterval(() => {
      setElapsedSec((s) => s + 1);
    }, 1000);
    return () => window.clearInterval(id);
  }, [isLive, isPaused]);

  // Sync preference changes live while session is running
  useEffect(() => {
    if (!isLive) return;
    void updateInterviewPreferences({
      mode,
      style,
      language,
      auto_assist: autoAssist,
    });
  }, [isLive, mode, style, language, autoAssist]);

  async function handleToggleAudioTest() {
    setError(null);
    try {
      if (testingAudio) {
        await stopAudioTest();
        setTestingAudio(false);
        setLevels({ system: 0, mic: 0 });
      } else {
        await startAudioTest(
          captureSystem && systemDeviceId ? systemDeviceId : null,
          captureMic && micDeviceId ? micDeviceId : null
        );
        setTestingAudio(true);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setTestingAudio(false);
    }
  }

  // Keyboard shortcut: Alt+A triggers Answer Now during live interview
  useEffect(() => {
    if (!isLive) return;
    function onKeyDown(e: KeyboardEvent) {
      if (e.altKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        void triggerInterviewAnswerNow();
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isLive]);

  function handleExportSessionNotes() {
    const title = activeBriefing
      ? `${activeBriefing.company_name} — ${activeBriefing.target_role}`
      : "General Interview";
    const lines: string[] = [
      `# Interview Session Notes — ${title}`,
      ``,
      `- **Date:** ${new Date().toLocaleString()}`,
      `- **Mode:** ${mode.toUpperCase()}`,
      `- **Duration:** ${formatDuration(elapsedSec)}`,
      ``,
      `## Coaching Answers (${cards.length})`,
      ``,
    ];
    for (const card of [...cards].reverse()) {
      lines.push(`### Q: ${card.trigger_text}`);
      lines.push(``);
      lines.push(card.answer_markdown);
      lines.push(``);
      lines.push(`---`);
      lines.push(``);
    }
    lines.push(`## Full Transcript (${transcript.length} turns)`);
    lines.push(``);
    for (const entry of transcript) {
      const who = entry.speaker === "interviewer" ? "Interviewer" : "Candidate";
      lines.push(`- **${who}:** ${entry.text}`);
    }

    const slug = activeBriefing
      ? activeBriefing.company_name.toLowerCase().replace(/\s+/g, "-")
      : "interview";
    downloadMarkdownFile(`${slug}-session-notes.md`, lines.join("\n"));
  }

  async function handleStartInterview() {
    setError(null);
    if (!isAiReady) {
      setError("Please connect your AI provider in Step 1 (AI Setup) first.");
      return;
    }

    try {
      if (testingAudio) {
        await stopAudioTest();
        setTestingAudio(false);
      }
      setTranscript([]);
      setCards([]);
      setElapsedSec(0);
      setIsPaused(false);
      setCoachingStatus({ state: "idle", message: null });

      await startInterviewSession({
        mode,
        style,
        language,
        company_id: selectedCompanyId || null,
        system_device_id:
          audioTranscriptionAvailable && captureSystem && systemDeviceId
            ? systemDeviceId
            : null,
        mic_device_id:
          audioTranscriptionAvailable && captureMic && micDeviceId
            ? micDeviceId
            : null,
        capture_system: audioTranscriptionAvailable && captureSystem,
        capture_mic: audioTranscriptionAvailable && captureMic,
        auto_assist: autoAssist,
        vad_sensitivity: vadSensitivity,
      });
      setIsLive(true);
      setLiveTab("coaching");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleTogglePause() {
    setError(null);
    try {
      const next = await pauseInterviewSession(!isPaused);
      setIsPaused(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleStopInterview() {
    setError(null);
    try {
      await stopInterviewSession();
    } finally {
      setIsLive(false);
      setIsPaused(false);
      setLevels({ system: 0, mic: 0 });
      setCoachingStatus({ state: "idle", message: null });
    }
  }

  async function handleManualSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!manualQuestion.trim() || sendingManual) return;
    setError(null);
    setSendingManual(true);
    try {
      const q = manualQuestion.trim();
      setManualQuestion("");
      await askManualInterviewQuestion(q);
      setLiveTab("coaching");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSendingManual(false);
    }
  }

  async function handleAnswerNow() {
    setError(null);
    try {
      await triggerInterviewAnswerNow();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleRefine(action: RefineAction) {
    if (refining) return;
    setError(null);
    setRefining(true);
    try {
      await refineInterviewAnswer(action);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setRefining(false);
    }
  }

  // ============================================================================
  // LIVE INTERVIEW VIEW
  // ============================================================================
  if (isLive) {
    const latestCard = cards[0] ?? null;
    const previousCards = cards.slice(1);

    return (
      <div className="mx-auto flex h-full max-w-5xl flex-col space-y-3 pb-4">
        {/* Live Control Bar */}
        <div className="rounded-2xl border border-slate-800 bg-slate-900/80 p-3.5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2.5">
            <div className="flex items-center gap-2.5">
              <span
                className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-semibold ${
                  isPaused
                    ? "bg-amber-500/15 text-amber-300 ring-1 ring-amber-500/30"
                    : "bg-emerald-500/15 text-emerald-300 ring-1 ring-emerald-500/30"
                }`}
              >
                <span
                  className={`h-2 w-2 rounded-full ${
                    isPaused ? "bg-amber-400" : "animate-pulse bg-emerald-400"
                  }`}
                />
                {isPaused ? "PAUSED" : "LIVE"}
              </span>
              <span className="font-mono text-xs text-slate-300">
                {formatDuration(elapsedSec)}
              </span>
              {activeBriefing && !compactMode && (
                <span className="truncate rounded-lg bg-slate-800/90 px-2 py-0.5 text-[11px] text-indigo-300">
                  {activeBriefing.company_name} · {activeBriefing.target_role}
                </span>
              )}
            </div>

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={handleAnswerNow}
                disabled={coachingStatus.state === "thinking"}
                className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:opacity-50"
                title="Flush interviewer audio buffer or answer the latest statement right now (Alt+A)"
              >
                <Zap className="h-3.5 w-3.5" />
                <span>Answer Now</span>
              </button>

              {(cards.length > 0 || transcript.length > 0) && (
                <button
                  type="button"
                  onClick={handleExportSessionNotes}
                  className="inline-flex items-center gap-1 rounded-xl border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
                  title="Export full transcript and coaching notes as Markdown"
                >
                  <Download className="h-3.5 w-3.5 text-indigo-400" />
                  {!compactMode && <span>Export</span>}
                </button>
              )}

              <button
                type="button"
                onClick={handleTogglePause}
                className="inline-flex items-center gap-1 rounded-xl border border-slate-700 bg-slate-950 px-2.5 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-800"
              >
                {isPaused ? (
                  <>
                    <Play className="h-3.5 w-3.5 text-emerald-400" />
                    <span>Resume</span>
                  </>
                ) : (
                  <>
                    <Pause className="h-3.5 w-3.5 text-amber-400" />
                    <span>Pause</span>
                  </>
                )}
              </button>

              <button
                type="button"
                onClick={handleStopInterview}
                className="inline-flex items-center gap-1 rounded-xl border border-rose-500/30 bg-rose-500/10 px-2.5 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/20"
              >
                <Square className="h-3.5 w-3.5 fill-rose-400" />
                <span>Stop</span>
              </button>
            </div>
          </div>

          {/* Live Audio Meters + Quick Mode/Style Switch */}
          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-800/80 pt-2.5">
            {audioTranscriptionAvailable ? (
              <div className="flex flex-1 min-w-[200px] items-center gap-4">
                {captureSystem && (
                  <div className="flex flex-1 items-center gap-2">
                    <Headphones className="h-3.5 w-3.5 shrink-0 text-indigo-400" />
                    <div className="w-full space-y-0.5">
                      <div className="flex justify-between text-[10px] text-slate-400">
                        <span>Interviewer</span>
                      </div>
                      <LevelBar level={levels.system} colorClass="bg-indigo-400" />
                    </div>
                  </div>
                )}
                {captureMic && (
                  <div className="flex flex-1 items-center gap-2">
                    <Mic className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                    <div className="w-full space-y-0.5">
                      <div className="flex justify-between text-[10px] text-slate-400">
                        <span>You</span>
                      </div>
                      <LevelBar level={levels.mic} colorClass="bg-emerald-400" />
                    </div>
                  </div>
                )}
              </div>
            ) : (
              <span className="text-[11px] text-amber-300/90">
                Text-only AI active — type or paste questions below.
              </span>
            )}

            <div className="flex flex-wrap items-center gap-1.5">
              <div className="inline-flex rounded-lg border border-slate-800 bg-slate-950 p-0.5 text-[11px]">
                {(["hr", "technical", "mixed"] as InterviewMode[]).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => setMode(m)}
                    className={`rounded-md px-2 py-0.5 font-medium uppercase transition ${
                      mode === m
                        ? "bg-indigo-600 text-white"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {m}
                  </button>
                ))}
              </div>
              <div className="inline-flex rounded-lg border border-slate-800 bg-slate-950 p-0.5 text-[11px]">
                <button
                  type="button"
                  onClick={() => setStyle("bullets")}
                  className={`rounded-md px-2 py-0.5 font-medium transition ${
                    style === "bullets"
                      ? "bg-slate-800 text-white"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  Bullets
                </button>
                <button
                  type="button"
                  onClick={() => setStyle("detailed")}
                  className={`rounded-md px-2 py-0.5 font-medium transition ${
                    style === "detailed"
                      ? "bg-slate-800 text-white"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  Detailed
                </button>
              </div>
            </div>
          </div>
        </div>

        {/* Live Sub-navigation Tabs */}
        <div className="flex items-center gap-1.5 rounded-xl border border-slate-800 bg-slate-900/50 p-1">
          <button
            type="button"
            onClick={() => setLiveTab("coaching")}
            className={`flex flex-1 items-center justify-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
              liveTab === "coaching"
                ? "bg-indigo-600 text-white"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            <Sparkles className="h-3.5 w-3.5" />
            <span>Coaching {cards.length > 0 ? `(${cards.length})` : ""}</span>
          </button>
          <button
            type="button"
            onClick={() => setLiveTab("transcript")}
            className={`flex flex-1 items-center justify-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
              liveTab === "transcript"
                ? "bg-indigo-600 text-white"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            <MessageSquare className="h-3.5 w-3.5" />
            <span>Transcript {transcript.length > 0 ? `(${transcript.length})` : ""}</span>
          </button>
          <button
            type="button"
            onClick={() => setLiveTab("company")}
            className={`flex flex-1 items-center justify-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
              liveTab === "company"
                ? "bg-indigo-600 text-white"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            <BookOpen className="h-3.5 w-3.5" />
            <span>Cheat Sheet</span>
          </button>
        </div>

        {/* Live Status / Error */}
        {error && (
          <div className="flex items-start gap-2 rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2.5 text-xs text-rose-200">
            <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
            <span>{error}</span>
          </div>
        )}

        {coachingStatus.state !== "idle" && (
          <div
            className={`flex items-center gap-2 rounded-xl border px-3.5 py-2.5 text-xs ${
              coachingStatus.state === "error"
                ? "border-rose-500/30 bg-rose-500/10 text-rose-200"
                : "border-indigo-500/30 bg-indigo-500/10 text-indigo-200"
            }`}
          >
            {coachingStatus.state === "error" ? (
              <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
            ) : (
              <Loader2 className="h-4 w-4 shrink-0 animate-spin text-indigo-400" />
            )}
            <span>{coachingStatus.message}</span>
          </div>
        )}

        {/* Main Content Pane */}
        <div className="flex-1 space-y-4 overflow-y-auto pr-1">
          {liveTab === "coaching" && (
            <>
              {latestCard ? (
                <div className="rounded-2xl border border-indigo-500/40 bg-slate-900/90 p-5 shadow-lg shadow-indigo-500/5 space-y-3">
                  <div className="flex flex-wrap items-start justify-between gap-2 border-b border-slate-800 pb-3">
                    <div className="min-w-0 flex-1">
                      <span className="text-[10px] font-semibold tracking-wider text-indigo-400 uppercase">
                        Latest Answer
                      </span>
                      <p className="mt-0.5 text-xs italic text-slate-300">
                        "{latestCard.trigger_text}"
                      </p>
                    </div>
                    <span className="shrink-0 rounded-full bg-slate-800 px-2 py-0.5 font-mono text-[10px] text-slate-400">
                      {(latestCard.latency_ms / 1000).toFixed(1)}s
                    </span>
                  </div>

                  <MarkdownView content={latestCard.answer_markdown} />

                  {/* One-click Refine Chips */}
                  <div className="flex flex-wrap items-center gap-2 border-t border-slate-800/80 pt-3">
                    <span className="text-[11px] text-slate-500">Quick refine:</span>
                    <button
                      type="button"
                      disabled={refining}
                      onClick={() => handleRefine("shorter")}
                      className="inline-flex items-center gap-1 rounded-lg border border-slate-700/80 bg-slate-950 px-2.5 py-1 text-[11px] text-slate-300 hover:border-indigo-500/50 hover:text-white disabled:opacity-50"
                    >
                      <Wand2 className="h-3 w-3 text-indigo-400" />
                      <span>Shorter (Bullets)</span>
                    </button>
                    <button
                      type="button"
                      disabled={refining}
                      onClick={() => handleRefine("star_format")}
                      className="inline-flex items-center gap-1 rounded-lg border border-slate-700/80 bg-slate-950 px-2.5 py-1 text-[11px] text-slate-300 hover:border-indigo-500/50 hover:text-white disabled:opacity-50"
                    >
                      <Sparkles className="h-3 w-3 text-emerald-400" />
                      <span>STAR Format</span>
                    </button>
                    <button
                      type="button"
                      disabled={refining}
                      onClick={() => handleRefine("deeper_technical")}
                      className="inline-flex items-center gap-1 rounded-lg border border-slate-700/80 bg-slate-950 px-2.5 py-1 text-[11px] text-slate-300 hover:border-indigo-500/50 hover:text-white disabled:opacity-50"
                    >
                      <Zap className="h-3 w-3 text-amber-400" />
                      <span>Go Deeper (Tech)</span>
                    </button>
                  </div>
                </div>
              ) : (
                <div className="rounded-2xl border border-dashed border-slate-800 bg-slate-900/40 p-8 text-center">
                  <Sparkles className="mx-auto h-7 w-7 text-indigo-400/80" />
                  <h4 className="mt-3 text-sm font-semibold text-white">
                    Listening for interview questions...
                  </h4>
                  <p className="mx-auto mt-1 max-w-md text-xs leading-relaxed text-slate-400">
                    When the interviewer finishes speaking, tailored talking points grounded in your Career Profile will appear right here. You can also click{" "}
                    <span className="font-medium text-indigo-300">Answer Now</span>{" "}
                    or type any question below.
                  </p>
                </div>
              )}

              {previousCards.length > 0 && (
                <div className="space-y-3">
                  <p className="text-[11px] font-semibold tracking-wider text-slate-500 uppercase">
                    Earlier in This Interview
                  </p>
                  {previousCards.map((card) => (
                    <div
                      key={card.id}
                      className="rounded-xl border border-slate-800/90 bg-slate-900/50 p-4 space-y-2"
                    >
                      <p className="text-xs font-medium text-slate-400">
                        Q: "{card.trigger_text}"
                      </p>
                      <MarkdownView content={card.answer_markdown} />
                    </div>
                  ))}
                </div>
              )}
            </>
          )}

          {liveTab === "transcript" && (
            <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-4 space-y-3">
              {transcript.length === 0 ? (
                <p className="py-6 text-center text-xs text-slate-400">
                  Live transcript will appear here as you and the interviewer speak.
                </p>
              ) : (
                transcript.map((entry) => (
                  <div
                    key={entry.id}
                    className={`rounded-xl border p-3 text-xs ${
                      entry.speaker === "interviewer"
                        ? "border-indigo-500/25 bg-indigo-500/10"
                        : "border-emerald-500/20 bg-emerald-500/5"
                    }`}
                  >
                    <div className="mb-1 flex items-center justify-between">
                      <span
                        className={`font-semibold ${
                          entry.speaker === "interviewer"
                            ? "text-indigo-300"
                            : "text-emerald-300"
                        }`}
                      >
                        {entry.speaker === "interviewer" ? "Interviewer" : "You"}
                      </span>
                      <span className="text-[10px] text-slate-500">
                        {new Date(entry.timestamp).toLocaleTimeString([], {
                          hour: "2-digit",
                          minute: "2-digit",
                          second: "2-digit",
                        })}
                      </span>
                    </div>
                    <p className="leading-relaxed text-slate-200">{entry.text}</p>
                  </div>
                ))
              )}
            </div>
          )}

          {liveTab === "company" && (
            <div className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5">
              {activeBriefing ? (
                <MarkdownView content={activeBriefing.briefing_markdown} />
              ) : (
                <p className="py-6 text-center text-xs text-slate-400">
                  No company briefing selected for this session. Generate one in Step 3 (Company Research) to keep a 1-page cheat sheet & interviewer questions handy here.
                </p>
              )}
            </div>
          )}
        </div>

        {/* Manual Question Input Bar (Always Accessible) */}
        <form
          onSubmit={handleManualSubmit}
          className="flex items-center gap-2 rounded-2xl border border-slate-800 bg-slate-900/90 p-2"
        >
          <input
            type="text"
            value={manualQuestion}
            onChange={(e) => setManualQuestion(e.target.value)}
            placeholder="Type or paste an interviewer question for instant coaching..."
            className="flex-1 bg-transparent px-2.5 py-1.5 text-xs text-white placeholder-slate-500 outline-none"
          />
          <button
            type="submit"
            disabled={sendingManual || !manualQuestion.trim()}
            className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-3.5 py-2 text-xs font-semibold text-white transition hover:bg-indigo-500 disabled:opacity-50"
          >
            {sendingManual ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Send className="h-3.5 w-3.5" />
            )}
            <span>Ask</span>
          </button>
        </form>
      </div>
    );
  }

  // ============================================================================
  // PRE-FLIGHT SETUP VIEW
  // ============================================================================
  return (
    <div className="mx-auto max-w-4xl space-y-5 pb-8">
      {error && (
        <div className="flex items-start gap-2 rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
          <span>{error}</span>
        </div>
      )}

      {/* 1. Readiness Overview */}
      <section
        className={`grid gap-3 ${
          compactMode ? "grid-cols-1" : "grid-cols-1 md:grid-cols-3"
        }`}
      >
        <button
          type="button"
          onClick={() => setActiveTab("ai_setup")}
          className="flex items-start gap-3 rounded-2xl border border-slate-800 bg-slate-900/60 p-4 text-left transition hover:border-slate-700"
        >
          <CheckCircle2
            className={`mt-0.5 h-4 w-4 shrink-0 ${
              isAiReady ? "text-emerald-400" : "text-slate-600"
            }`}
          />
          <div className="min-w-0">
            <p className="text-[11px] font-medium text-slate-400">Active AI</p>
            <p className="truncate text-xs font-semibold text-white">
              {activeProviderMeta?.name ?? "Not configured"}
            </p>
            <p className="truncate text-[11px] text-slate-500">
              {activeProviderCfg?.model || "Click to configure"}
            </p>
          </div>
        </button>

        <button
          type="button"
          onClick={() => setActiveTab("career")}
          className="flex items-start gap-3 rounded-2xl border border-slate-800 bg-slate-900/60 p-4 text-left transition hover:border-slate-700"
        >
          <FileText
            className={`mt-0.5 h-4 w-4 shrink-0 ${
              careerProfile?.is_customized ? "text-emerald-400" : "text-amber-400"
            }`}
          />
          <div className="min-w-0">
            <p className="text-[11px] font-medium text-slate-400">Career Profile</p>
            <p className="truncate text-xs font-semibold text-white">
              {careerProfile?.is_customized ? "Ready & Loaded" : "Starter Template"}
            </p>
            <p className="truncate text-[11px] text-slate-500">
              {careerProfile?.is_customized
                ? "AI grounded in your career"
                : "Add your details in Step 2"}
            </p>
          </div>
        </button>

        <div className="flex items-start gap-3 rounded-2xl border border-slate-800 bg-slate-900/60 p-4">
          <Building2
            className={`mt-0.5 h-4 w-4 shrink-0 ${
              activeBriefing ? "text-indigo-400" : "text-slate-500"
            }`}
          />
          <div className="min-w-0 flex-1 space-y-1.5">
            <p className="text-[11px] font-medium text-slate-400">
              Target Company & Role
            </p>
            <DarkSelect
              value={selectedCompanyId}
              onChange={setSelectedCompanyId}
              options={[
                { value: "", label: "General Interview (Career Profile only)" },
                ...companyStore.briefings.map((b) => ({
                  value: b.id,
                  label: `${b.company_name} — ${b.target_role}`,
                })),
              ]}
            />
          </div>
        </div>
      </section>

      {/* 2. Interview Mode & Response Format */}
      <section className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-5">
        <div className="space-y-2.5">
          <h3 className="text-sm font-semibold text-white">
            1. Interview Context & Coaching Style
          </h3>
          <div
            className={`grid gap-2.5 ${
              compactMode ? "grid-cols-1" : "grid-cols-1 sm:grid-cols-3"
            }`}
          >
            {MODE_OPTIONS.map((opt) => (
              <button
                key={opt.id}
                type="button"
                onClick={() => setMode(opt.id)}
                className={`rounded-xl border p-3.5 text-left transition ${
                  mode === opt.id
                    ? "border-indigo-500 bg-indigo-500/15 text-white"
                    : "border-slate-800 bg-slate-950/60 text-slate-300 hover:border-slate-700"
                }`}
              >
                <p className="text-xs font-semibold">{opt.label}</p>
                <p className="mt-1 text-[11px] text-slate-400">{opt.desc}</p>
              </button>
            ))}
          </div>
        </div>

        <div
          className={`grid gap-4 ${
            compactMode ? "grid-cols-1" : "grid-cols-1 md:grid-cols-2"
          }`}
        >
          <div className="space-y-2">
            <span className="text-xs font-medium text-slate-300">
              Assistance Format
            </span>
            <div className="grid grid-cols-2 gap-2">
              {STYLE_OPTIONS.map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setStyle(opt.id)}
                  className={`rounded-xl border p-3 text-left transition ${
                    style === opt.id
                      ? "border-indigo-500 bg-indigo-500/15 text-white"
                      : "border-slate-800 bg-slate-950/60 text-slate-300 hover:border-slate-700"
                  }`}
                >
                  <p className="text-xs font-semibold">{opt.label}</p>
                  <p className="mt-0.5 text-[10px] text-slate-400">{opt.desc}</p>
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-2">
            <span className="text-xs font-medium text-slate-300">
              Interview Language
            </span>
            <div className="grid grid-cols-4 gap-1.5 rounded-xl border border-slate-800 bg-slate-950 p-1">
              {LANGUAGES.map((lang) => (
                <button
                  key={lang}
                  type="button"
                  onClick={() => setLanguage(lang)}
                  className={`rounded-lg px-2 py-2 text-xs font-medium transition ${
                    language === lang
                      ? "bg-indigo-600 text-white shadow-sm"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  {lang}
                </button>
              ))}
            </div>
            <label className="flex cursor-pointer items-center gap-2 pt-1 text-xs text-slate-300">
              <input
                type="checkbox"
                checked={autoAssist}
                onChange={(e) => setAutoAssist(e.target.checked)}
                className="h-3.5 w-3.5 rounded accent-indigo-500"
              />
              <span>Auto-generate coaching when the interviewer asks a question</span>
            </label>
          </div>
        </div>
      </section>

      {/* 3. Audio Setup & Live Level Check */}
      <section className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800/80 pb-3">
          <div>
            <h3 className="flex items-center gap-2 text-sm font-semibold text-white">
              <Volume2 className="h-4 w-4 text-indigo-400" />
              <span>2. Audio Channels (Interviewer + Microphone)</span>
            </h3>
            <p className="mt-0.5 text-[11px] text-slate-400">
              {devices?.backend_note ?? "Discovering audio devices..."} ·{" "}
              <span className="text-indigo-300">STT: {sttLabel}</span>
            </p>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={refreshDevices}
              disabled={loadingDevices}
              className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-950 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${loadingDevices ? "animate-spin" : ""}`}
              />
              <span>Refresh</span>
            </button>

            <button
              type="button"
              onClick={handleToggleAudioTest}
              className={`inline-flex items-center gap-1.5 rounded-xl px-3 py-1.5 text-xs font-medium transition ${
                testingAudio
                  ? "bg-emerald-600 text-white hover:bg-emerald-500"
                  : "border border-indigo-500/40 bg-indigo-500/15 text-indigo-200 hover:bg-indigo-500/25"
              }`}
            >
              <Volume2 className="h-3.5 w-3.5" />
              <span>{testingAudio ? "Stop Audio Test" : "Test Audio Levels"}</span>
            </button>
          </div>
        </div>

        {!audioTranscriptionAvailable && (
          <div className="flex items-start gap-2.5 rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-xs text-amber-200">
            <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <p className="font-medium">Live audio transcription needs one quick setup</p>
              <p className="mt-0.5 text-amber-200/80">
                {sttEngine === "local_whisper"
                  ? `Download the Local Whisper '${localWhisperModel}' model in Step 1 (AI Setup) to enable free offline audio capture.`
                  : sttEngine === "groq_whisper"
                  ? "Save a Groq API key in Step 1 (AI Setup) to pair Groq Whisper with your active AI."
                  : sttEngine === "openai_whisper"
                  ? "Save an OpenAI API key in Step 1 (AI Setup) to pair OpenAI Whisper with your active AI."
                  : `${activeProviderMeta?.name} is text-only. Enable free Local Whisper in Step 1 (AI Setup), or switch to Gemini / OpenAI / Groq for automatic live audio.`}
              </p>
            </div>
          </div>
        )}

        <div
          className={`grid gap-4 ${
            compactMode ? "grid-cols-1" : "grid-cols-1 md:grid-cols-2"
          }`}
        >
          {/* Interviewer Loopback */}
          <div className="space-y-2.5 rounded-xl border border-slate-800 bg-slate-950/70 p-4">
            <div className="flex items-center justify-between">
              <label className="flex items-center gap-2 text-xs font-semibold text-white">
                <Headphones className="h-4 w-4 text-indigo-400" />
                <span>Interviewer Audio (System Output)</span>
              </label>
              <input
                type="checkbox"
                checked={captureSystem}
                onChange={(e) => setCaptureSystem(e.target.checked)}
                className="h-4 w-4 rounded accent-indigo-500"
              />
            </div>

            <DarkSelect
              value={systemDeviceId}
              onChange={setSystemDeviceId}
              disabled={!captureSystem}
              placeholder="No system output monitor found"
              options={
                devices?.system_outputs.map((dev) => ({
                  value: dev.id,
                  label: `${dev.is_default ? "★ " : ""}${dev.name}`,
                })) ?? []
              }
            />

            <div className="space-y-1">
              <div className="flex justify-between text-[10px] text-slate-500">
                <span>Captures Google Meet, Zoom, Teams audio</span>
                <span>{Math.round(levels.system * 100)}%</span>
              </div>
              <LevelBar level={levels.system} colorClass="bg-indigo-400" />
            </div>
          </div>

          {/* Candidate Microphone */}
          <div className="space-y-2.5 rounded-xl border border-slate-800 bg-slate-950/70 p-4">
            <div className="flex items-center justify-between">
              <label className="flex items-center gap-2 text-xs font-semibold text-white">
                <Mic className="h-4 w-4 text-emerald-400" />
                <span>Your Microphone</span>
              </label>
              <input
                type="checkbox"
                checked={captureMic}
                onChange={(e) => setCaptureMic(e.target.checked)}
                className="h-4 w-4 rounded accent-emerald-500"
              />
            </div>

            <DarkSelect
              value={micDeviceId}
              onChange={setMicDeviceId}
              disabled={!captureMic}
              placeholder="No microphone found"
              options={
                devices?.microphones.map((dev) => ({
                  value: dev.id,
                  label: `${dev.is_default ? "★ " : ""}${dev.name}`,
                })) ?? []
              }
            />

            <div className="space-y-1">
              <div className="flex justify-between text-[10px] text-slate-500">
                <span>Tracks your replies for follow-up context</span>
                <span>{Math.round(levels.mic * 100)}%</span>
              </div>
              <LevelBar level={levels.mic} colorClass="bg-emerald-400" />
            </div>
          </div>
        </div>

        {/* Speech Detection Sensitivity */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-800/80 pt-3">
          <span className="text-xs text-slate-400">
            Voice Detection Sensitivity:
          </span>
          <div className="inline-flex rounded-xl border border-slate-800 bg-slate-950 p-1">
            {(
              [
                { id: "sensitive", label: "Sensitive (Quiet Voice)" },
                { id: "balanced", label: "Balanced" },
                { id: "noisy_room", label: "Noisy Room" },
              ] as const
            ).map((opt) => (
              <button
                key={opt.id}
                type="button"
                onClick={() => setVadSensitivity(opt.id)}
                className={`rounded-lg px-2.5 py-1 text-[11px] font-medium transition ${
                  vadSensitivity === opt.id
                    ? "bg-indigo-600 text-white"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>
      </section>

      {/* Start Button */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-indigo-500/30 bg-indigo-500/10 p-4">
        <p className="text-xs text-indigo-100/90">
          Tip: Once you hit Play, click{" "}
          <span className="font-semibold text-white">Compact / Always on Top</span>{" "}
          in the top bar to pin Interview Helper right next to your webcam.
        </p>

        <button
          type="button"
          onClick={handleStartInterview}
          className="inline-flex items-center gap-2 rounded-xl bg-gradient-to-r from-indigo-600 to-violet-600 px-6 py-3 text-sm font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:from-indigo-500 hover:to-violet-500"
        >
          <Play className="h-4 w-4 fill-white" />
          <span>Start Live Interview</span>
        </button>
      </div>
    </div>
  );
}
