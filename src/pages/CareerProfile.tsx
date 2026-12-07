import { useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  Copy,
  Download,
  Eye,
  FileText,
  FileUp,
  Loader2,
  PenLine,
  RotateCcw,
  Save,
  Sparkles,
  Wand2,
} from "lucide-react";
import { MarkdownView } from "../components/MarkdownView";
import {
  downloadMarkdownFile,
  extractPdfText,
  getDefaultCareerTemplate,
} from "../lib/tauri";
import { useAppStore } from "../stores/appStore";

type ProfileMode = "structured" | "brain_dump";
type ViewStyle = "split" | "edit" | "preview";

const LANGUAGES = ["English", "Portuguese", "Spanish"];

export function CareerProfile() {
  const { careerProfile, compactMode, saveCareer, organizeCareer } = useAppStore();

  const [mode, setMode] = useState<ProfileMode>("structured");
  const [viewStyle, setViewStyle] = useState<ViewStyle>("split");
  const [content, setContent] = useState("");
  const [rawNotes, setRawNotes] = useState("");
  const [language, setLanguage] = useState("English");

  const [saving, setSaving] = useState(false);
  const [organizing, setOrganizing] = useState(false);
  const [importing, setImporting] = useState(false);
  const [copied, setCopied] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const importTargetRef = useRef<"structured" | "brain_dump">("structured");

  useEffect(() => {
    if (careerProfile) {
      setContent(careerProfile.content);
      setRawNotes(careerProfile.raw_notes);
    }
  }, [careerProfile]);

  const hasUnsavedChanges =
    careerProfile !== null &&
    (content !== careerProfile.content || rawNotes !== careerProfile.raw_notes);

  const effectiveViewStyle: ViewStyle =
    compactMode && viewStyle === "split" ? "edit" : viewStyle;

  const wordCount = content.trim() ? content.trim().split(/\s+/).length : 0;

  async function handleSave(overrideContent?: string, overrideNotes?: string) {
    setError(null);
    setNotice(null);
    setSaving(true);
    try {
      await saveCareer({
        content: overrideContent ?? content,
        raw_notes: overrideNotes ?? rawNotes,
      });
      setNotice("Career profile saved locally (also exported as career_summary.md).");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleResetTemplate() {
    setError(null);
    setNotice(null);
    try {
      const tpl = await getDefaultCareerTemplate();
      setContent(tpl);
      setMode("structured");
      setNotice("Loaded the default guided template. Click Save Profile to keep it.");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  function triggerFileImport(target: "structured" | "brain_dump") {
    importTargetRef.current = target;
    fileInputRef.current?.click();
  }

  async function handleFileSelected(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;

    setError(null);
    setNotice(null);
    setImporting(true);
    try {
      let text = "";
      if (file.name.toLowerCase().endsWith(".pdf")) {
        const buffer = await file.arrayBuffer();
        text = await extractPdfText(new Uint8Array(buffer));
      } else {
        text = await file.text();
      }

      if (importTargetRef.current === "brain_dump") {
        setRawNotes((prev) => (prev.trim() ? `${prev.trim()}\n\n${text}` : text));
        setNotice(`Imported "${file.name}" into Brain Dump. Click "Organize with AI" to structure it.`);
      } else {
        setContent(text);
        setNotice(`Imported "${file.name}". Review and click Save Profile.`);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setImporting(false);
    }
  }

  async function handleOrganizeWithAI() {
    setError(null);
    setNotice(null);
    if (!rawNotes.trim()) {
      setError("Paste your career notes, projects, or resume into the Brain Dump box first.");
      return;
    }
    setOrganizing(true);
    try {
      const res = await organizeCareer({
        raw_notes: rawNotes,
        existing_content: careerProfile?.is_customized ? content : null,
        language,
      });
      setContent(res.structured_markdown);
      await saveCareer({
        content: res.structured_markdown,
        raw_notes: rawNotes,
      });
      setMode("structured");
      setNotice(
        `AI structured and saved your career profile in ${(res.latency_ms / 1000).toFixed(1)}s.`
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setOrganizing(false);
    }
  }

  async function handleCopy() {
    try {
      await navigator.clipboard.writeText(content);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      setError("Could not copy to clipboard.");
    }
  }

  return (
    <div className="mx-auto flex max-w-6xl flex-col space-y-4 pb-8">
      <input
        ref={fileInputRef}
        type="file"
        accept=".txt,.md,.markdown,.pdf"
        onChange={handleFileSelected}
        className="hidden"
      />

      {/* Top Mode Switcher + Actions */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-800 bg-slate-900/60 p-3">
        <div className="flex items-center gap-1.5 rounded-xl bg-slate-950/90 p-1">
          <button
            type="button"
            onClick={() => setMode("structured")}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
              mode === "structured"
                ? "bg-indigo-600 text-white shadow-sm"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            <FileText className="h-3.5 w-3.5" />
            <span>Structured Profile</span>
          </button>
          <button
            type="button"
            onClick={() => setMode("brain_dump")}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
              mode === "brain_dump"
                ? "bg-indigo-600 text-white shadow-sm"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            <Wand2 className="h-3.5 w-3.5" />
            <span>Brain Dump → AI Organizer</span>
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => triggerFileImport(mode)}
            disabled={importing}
            className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-950 px-3 py-1.5 text-xs font-medium text-slate-300 transition hover:border-slate-600 hover:text-white disabled:opacity-50"
            title="Import a .txt, .md, or .pdf resume"
          >
            {importing ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin text-indigo-400" />
            ) : (
              <FileUp className="h-3.5 w-3.5 text-indigo-400" />
            )}
            <span>Import File (.pdf / .md / .txt)</span>
          </button>

          {mode === "structured" && (
            <>
              <button
                type="button"
                onClick={handleCopy}
                className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-950 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
                title="Copy Markdown"
              >
                {copied ? (
                  <Check className="h-3.5 w-3.5 text-emerald-400" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                <span>{copied ? "Copied" : "Copy"}</span>
              </button>

              <button
                type="button"
                onClick={() => downloadMarkdownFile("career-profile.md", content)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-950 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
                title="Download as Markdown"
              >
                <Download className="h-3.5 w-3.5" />
                <span>Export .md</span>
              </button>
            </>
          )}

          <button
            type="button"
            onClick={() => handleSave()}
            disabled={saving}
            className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-sm shadow-indigo-500/20 transition hover:bg-indigo-500 disabled:opacity-50"
          >
            {saving ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Save className="h-3.5 w-3.5" />
            )}
            <span>{saving ? "Saving..." : hasUnsavedChanges ? "Save Profile*" : "Save Profile"}</span>
          </button>
        </div>
      </div>

      {/* Status Banners */}
      {error && (
        <div className="flex items-start gap-2 rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-rose-400" />
          <span>{error}</span>
        </div>
      )}

      {notice && (
        <div className="flex items-center gap-2 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-2.5 text-xs text-emerald-200">
          <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
          <span>{notice}</span>
        </div>
      )}

      {mode === "brain_dump" ? (
        <section className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-4">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
              <h3 className="flex items-center gap-2 text-sm font-semibold text-white">
                <Sparkles className="h-4 w-4 text-indigo-400" />
                <span>Career Brain Dump</span>
              </h3>
              <p className="mt-1 text-xs leading-relaxed text-slate-400">
                Write everything you remember about your career, projects, numbers, challenges, and achievements — or import your PDF resume. Your connected AI will organize it into a clean, structured knowledge base without inventing anything.
              </p>
            </div>

            <div className="flex items-center gap-2">
              <span className="text-xs text-slate-400">Output language:</span>
              <div className="inline-flex items-center rounded-xl border border-slate-800 bg-slate-950 p-1">
                {LANGUAGES.map((lang) => (
                  <button
                    key={lang}
                    type="button"
                    onClick={() => setLanguage(lang)}
                    className={`rounded-lg px-2.5 py-1 text-xs font-medium transition ${
                      language === lang
                        ? "bg-indigo-600 text-white shadow-sm"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    {lang}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <textarea
            value={rawNotes}
            onChange={(e) => setRawNotes(e.target.value)}
            rows={14}
            placeholder={`Example:\n- Worked at Acme Corp from 2022 to 2025 as a Backend Engineer. Built a billing microservice in Node.js + PostgreSQL that handled 50k invoices/day...\n- Biggest challenge: production outage during Black Friday, diagnosed a connection pool bottleneck and reduced p99 latency from 4s to 180ms...\n- Skills: TypeScript, React, Python, Docker, AWS...`}
            className="w-full rounded-xl border border-slate-700/80 bg-slate-950 p-4 text-sm leading-relaxed text-slate-100 placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
          />

          <div className="flex flex-wrap items-center justify-between gap-3">
            <p className="text-[11px] text-slate-500">
              Tip: If you already customized your Structured Profile, the AI will merge and enrich it rather than erasing facts.
            </p>

            <button
              type="button"
              onClick={handleOrganizeWithAI}
              disabled={organizing || !rawNotes.trim()}
              className="inline-flex items-center gap-2 rounded-xl bg-gradient-to-r from-indigo-600 to-violet-600 px-4 py-2.5 text-xs font-semibold text-white shadow-md shadow-indigo-500/20 transition hover:from-indigo-500 hover:to-violet-500 disabled:opacity-50"
            >
              {organizing ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Wand2 className="h-4 w-4" />
              )}
              <span>
                {organizing ? "Organizing with AI..." : "Organize into Structured Profile"}
              </span>
            </button>
          </div>
        </section>
      ) : (
        <section className="space-y-3">
          {/* Editor Sub-toolbar */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-xs text-slate-400">
              <span
                className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                  careerProfile?.is_customized
                    ? "bg-emerald-500/15 text-emerald-300"
                    : "bg-amber-500/15 text-amber-300"
                }`}
              >
                {careerProfile?.is_customized ? "Customized & AI-Ready" : "Starter Template"}
              </span>
              <span>{wordCount} words</span>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={handleResetTemplate}
                className="inline-flex items-center gap-1 rounded-lg px-2 py-1 text-[11px] text-slate-400 hover:bg-slate-800 hover:text-slate-200"
                title="Reset editor back to the guided starter template"
              >
                <RotateCcw className="h-3 w-3" />
                <span>Reset Template</span>
              </button>

              <div className="flex items-center rounded-lg border border-slate-800 bg-slate-900 p-0.5 text-[11px]">
                <button
                  type="button"
                  onClick={() => setViewStyle("edit")}
                  className={`inline-flex items-center gap-1 rounded-md px-2 py-1 transition ${
                    effectiveViewStyle === "edit"
                      ? "bg-slate-800 text-white"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  <PenLine className="h-3 w-3" />
                  <span>Edit</span>
                </button>
                {!compactMode && (
                  <button
                    type="button"
                    onClick={() => setViewStyle("split")}
                    className={`rounded-md px-2 py-1 transition ${
                      effectiveViewStyle === "split"
                        ? "bg-slate-800 text-white"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    Split
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => setViewStyle("preview")}
                  className={`inline-flex items-center gap-1 rounded-md px-2 py-1 transition ${
                    effectiveViewStyle === "preview"
                      ? "bg-slate-800 text-white"
                      : "text-slate-400 hover:text-slate-200"
                  }`}
                >
                  <Eye className="h-3 w-3" />
                  <span>Preview</span>
                </button>
              </div>
            </div>
          </div>

          {/* Editor / Preview Grid */}
          <div
            className={`grid gap-4 ${
              effectiveViewStyle === "split" ? "grid-cols-1 lg:grid-cols-2" : "grid-cols-1"
            }`}
          >
            {(effectiveViewStyle === "edit" || effectiveViewStyle === "split") && (
              <div className="flex flex-col overflow-hidden rounded-2xl border border-slate-800 bg-slate-900/50">
                <div className="border-b border-slate-800/80 px-4 py-2 text-[11px] font-medium text-slate-400">
                  Markdown Source
                </div>
                <textarea
                  value={content}
                  onChange={(e) => setContent(e.target.value)}
                  className="min-h-[460px] w-full flex-1 resize-y bg-slate-950/70 p-4 font-mono text-xs leading-relaxed text-slate-200 outline-none"
                />
              </div>
            )}

            {(effectiveViewStyle === "preview" || effectiveViewStyle === "split") && (
              <div className="flex flex-col overflow-hidden rounded-2xl border border-slate-800 bg-slate-900/50">
                <div className="border-b border-slate-800/80 px-4 py-2 text-[11px] font-medium text-slate-400">
                  Formatted Preview
                </div>
                <div className="max-h-[540px] min-h-[460px] overflow-y-auto p-5">
                  <MarkdownView content={content} />
                </div>
              </div>
            )}
          </div>
        </section>
      )}
    </div>
  );
}
