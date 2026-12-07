import { useEffect, useState } from "react";
import {
  AlertCircle,
  Building2,
  Check,
  CheckCircle2,
  Copy,
  Download,
  ExternalLink,
  Eye,
  Globe,
  Loader2,
  PenLine,
  Plus,
  Save,
  Search,
  Sparkles,
  Star,
  Trash2,
} from "lucide-react";
import { MarkdownView } from "../components/MarkdownView";
import { downloadMarkdownFile, openExternalUrl } from "../lib/tauri";
import { useAppStore } from "../stores/appStore";

const LANGUAGES = ["English", "Portuguese", "Spanish"];

export function CompanyResearch() {
  const {
    companyStore,
    compactMode,
    generateCompany,
    updateBriefing,
    setActiveCompany,
    deleteCompany,
  } = useAppStore();

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [showNewForm, setShowNewForm] = useState(false);

  // New research form state
  const [companyName, setCompanyName] = useState("");
  const [targetRole, setTargetRole] = useState("");
  const [companyUrl, setCompanyUrl] = useState("");
  const [jobDescription, setJobDescription] = useState("");
  const [language, setLanguage] = useState("English");

  // Viewer / editor state
  const [editing, setEditing] = useState(false);
  const [editMarkdown, setEditMarkdown] = useState("");
  const [generating, setGenerating] = useState(false);
  const [savingEdit, setSavingEdit] = useState(false);
  const [copied, setCopied] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Keep selected briefing synced with store
  useEffect(() => {
    if (companyStore.briefings.length === 0) {
      setSelectedId(null);
      setShowNewForm(true);
      return;
    }
    if (!selectedId || !companyStore.briefings.some((b) => b.id === selectedId)) {
      setSelectedId(companyStore.active_id ?? companyStore.briefings[0].id);
    }
  }, [companyStore, selectedId]);

  const selectedBriefing =
    companyStore.briefings.find((b) => b.id === selectedId) ?? null;

  useEffect(() => {
    if (selectedBriefing) {
      setEditMarkdown(selectedBriefing.briefing_markdown);
      setEditing(false);
    }
  }, [selectedBriefing?.id]);

  async function handleGenerate(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setNotice(null);

    if (!companyName.trim() || !targetRole.trim()) {
      setError("Please enter both the company name and your target role.");
      return;
    }

    setGenerating(true);
    try {
      const res = await generateCompany({
        company_name: companyName.trim(),
        target_role: targetRole.trim(),
        company_url: companyUrl.trim() || null,
        job_description: jobDescription.trim() || null,
        language,
      });
      setSelectedId(res.briefing.id);
      setShowNewForm(false);
      setCompanyName("");
      setTargetRole("");
      setCompanyUrl("");
      setJobDescription("");
      setNotice(
        `Generated 1-page briefing for ${res.briefing.company_name} (${res.briefing.sources.length} web sources checked, ${(res.latency_ms / 1000).toFixed(1)}s) and set it as active for your interview.`
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setGenerating(false);
    }
  }

  async function handleSaveEdit() {
    if (!selectedBriefing) return;
    setError(null);
    setNotice(null);
    setSavingEdit(true);
    try {
      await updateBriefing({
        id: selectedBriefing.id,
        company_name: selectedBriefing.company_name,
        target_role: selectedBriefing.target_role,
        briefing_markdown: editMarkdown,
      });
      setEditing(false);
      setNotice("Briefing changes saved.");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingEdit(false);
    }
  }

  async function handleSetActive(id: string) {
    setError(null);
    try {
      await setActiveCompany(id);
      setNotice("Active target company updated for the Interview Room.");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDelete(id: string) {
    setError(null);
    setNotice(null);
    try {
      await deleteCompany(id);
      setNotice("Company briefing removed.");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleCopy() {
    if (!selectedBriefing) return;
    try {
      await navigator.clipboard.writeText(selectedBriefing.briefing_markdown);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      setError("Could not copy briefing.");
    }
  }

  return (
    <div className="mx-auto max-w-6xl space-y-5 pb-8">
      {/* Saved Briefings Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-800 bg-slate-900/60 p-3">
        <div className="flex flex-wrap items-center gap-2">
          {companyStore.briefings.length === 0 ? (
            <span className="px-2 text-xs text-slate-400">
              No saved company briefings yet — research your first target company below.
            </span>
          ) : (
            companyStore.briefings.map((item) => {
              const isSelected = !showNewForm && selectedId === item.id;
              const isActive = companyStore.active_id === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => {
                    setSelectedId(item.id);
                    setShowNewForm(false);
                    setNotice(null);
                    setError(null);
                  }}
                  className={`inline-flex items-center gap-2 rounded-xl border px-3 py-1.5 text-xs transition ${
                    isSelected
                      ? "border-indigo-500 bg-indigo-500/15 text-white"
                      : "border-slate-800 bg-slate-950/70 text-slate-300 hover:border-slate-700 hover:text-white"
                  }`}
                >
                  {isActive && (
                    <Star className="h-3.5 w-3.5 fill-emerald-400 text-emerald-400" />
                  )}
                  <span className="font-medium">{item.company_name}</span>
                  <span className="text-[11px] text-slate-400">· {item.target_role}</span>
                </button>
              );
            })
          )}
        </div>

        <button
          type="button"
          onClick={() => {
            setShowNewForm((prev) => !prev || companyStore.briefings.length === 0);
            setError(null);
            setNotice(null);
          }}
          className="inline-flex shrink-0 items-center gap-1.5 rounded-xl bg-indigo-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-sm shadow-indigo-500/20 transition hover:bg-indigo-500"
        >
          <Plus className="h-3.5 w-3.5" />
          <span>New Company Research</span>
        </button>
      </div>

      {/* Feedback Banners */}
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

      {/* New Research Form */}
      {showNewForm && (
        <form
          onSubmit={handleGenerate}
          className="rounded-2xl border border-slate-800 bg-slate-900/60 p-5 space-y-4"
        >
          <div className="flex items-start justify-between gap-3 border-b border-slate-800/80 pb-3.5">
            <div>
              <h3 className="flex items-center gap-2 text-sm font-semibold text-white">
                <Search className="h-4 w-4 text-indigo-400" />
                <span>Research a Company & Target Role</span>
              </h3>
              <p className="mt-0.5 text-xs text-slate-400">
                Searches the public web (no extra search API key required) and generates a 1-page briefing + HR & Technical questions to ask your interviewers.
              </p>
            </div>
            {companyStore.briefings.length > 0 && (
              <button
                type="button"
                onClick={() => setShowNewForm(false)}
                className="text-xs text-slate-400 hover:text-slate-200"
              >
                Cancel
              </button>
            )}
          </div>

          <div
            className={`grid gap-4 ${
              compactMode ? "grid-cols-1" : "grid-cols-1 md:grid-cols-2"
            }`}
          >
            <div className="space-y-1.5">
              <label className="text-xs font-medium text-slate-300">
                Company Name <span className="text-rose-400">*</span>
              </label>
              <input
                type="text"
                value={companyName}
                onChange={(e) => setCompanyName(e.target.value)}
                placeholder="e.g., Stripe, Nubank, Datadog, Local Startup..."
                className="w-full rounded-xl border border-slate-700/80 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
                required
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium text-slate-300">
                Target Role <span className="text-rose-400">*</span>
              </label>
              <input
                type="text"
                value={targetRole}
                onChange={(e) => setTargetRole(e.target.value)}
                placeholder="e.g., Senior Backend Engineer, Product Manager, UX Designer..."
                className="w-full rounded-xl border border-slate-700/80 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
                required
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium text-slate-300">
                Official Website URL{" "}
                <span className="font-normal text-slate-500">(optional — helps for smaller companies)</span>
              </label>
              <input
                type="text"
                value={companyUrl}
                onChange={(e) => setCompanyUrl(e.target.value)}
                placeholder="https://company.com"
                className="w-full rounded-xl border border-slate-700/80 bg-slate-950 px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium text-slate-300">
                Briefing Language
              </label>
              <div className="grid grid-cols-3 gap-1.5 rounded-xl border border-slate-700/80 bg-slate-950 p-1">
                {LANGUAGES.map((lang) => (
                  <button
                    key={lang}
                    type="button"
                    onClick={() => setLanguage(lang)}
                    className={`rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                      language === lang
                        ? "bg-indigo-600 text-white shadow-sm"
                        : "text-slate-400 hover:bg-slate-900 hover:text-slate-200"
                    }`}
                  >
                    {lang}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-slate-300">
              Job Description{" "}
              <span className="font-normal text-slate-500">(optional — paste for sharper technical questions & role alignment)</span>
            </label>
            <textarea
              value={jobDescription}
              onChange={(e) => setJobDescription(e.target.value)}
              rows={4}
              placeholder="Paste the job posting requirements or responsibilities here..."
              className="w-full rounded-xl border border-slate-700/80 bg-slate-950 p-3.5 text-xs leading-relaxed text-slate-100 placeholder-slate-500 outline-none transition focus:border-indigo-500 focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
            <p className="text-[11px] text-slate-500">
              Uses your active AI provider + career profile (if customized) for tailored role alignment.
            </p>
            <button
              type="submit"
              disabled={generating}
              className="inline-flex items-center gap-2 rounded-xl bg-gradient-to-r from-indigo-600 to-violet-600 px-4 py-2.5 text-xs font-semibold text-white shadow-md shadow-indigo-500/20 transition hover:from-indigo-500 hover:to-violet-500 disabled:opacity-50"
            >
              {generating ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : (
                <Sparkles className="h-4 w-4" />
              )}
              <span>
                {generating
                  ? "Searching web & generating briefing..."
                  : "Research & Generate 1-Page Briefing"}
              </span>
            </button>
          </div>
        </form>
      )}

      {/* Selected Briefing Viewer */}
      {!showNewForm && selectedBriefing && (
        <section className="overflow-hidden rounded-2xl border border-slate-800 bg-slate-900/60">
          {/* Briefing Header */}
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800/80 bg-slate-950/60 px-5 py-4">
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-indigo-500/15 text-indigo-300 ring-1 ring-indigo-500/30">
                <Building2 className="h-5 w-5" />
              </div>
              <div>
                <div className="flex flex-wrap items-center gap-2">
                  <h3 className="text-base font-semibold text-white">
                    {selectedBriefing.company_name}
                  </h3>
                  {companyStore.active_id === selectedBriefing.id && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-semibold text-emerald-300 ring-1 ring-emerald-500/25">
                      <Star className="h-2.5 w-2.5 fill-emerald-400" />
                      Active for Interview
                    </span>
                  )}
                </div>
                <p className="text-xs text-slate-400">
                  Target Role: <span className="text-slate-200">{selectedBriefing.target_role}</span>
                </p>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {companyStore.active_id !== selectedBriefing.id && (
                <button
                  type="button"
                  onClick={() => handleSetActive(selectedBriefing.id)}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600/20 px-3 py-1.5 text-xs font-medium text-emerald-300 ring-1 ring-emerald-500/30 transition hover:bg-emerald-600/30"
                >
                  <Star className="h-3.5 w-3.5" />
                  <span>Set Active</span>
                </button>
              )}

              <button
                type="button"
                onClick={() => {
                  setEditMarkdown(selectedBriefing.briefing_markdown);
                  setEditing((e) => !e);
                }}
                className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-900 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
              >
                {editing ? <Eye className="h-3.5 w-3.5" /> : <PenLine className="h-3.5 w-3.5" />}
                <span>{editing ? "Preview" : "Edit"}</span>
              </button>

              <button
                type="button"
                onClick={handleCopy}
                className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-900 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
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
                onClick={() =>
                  downloadMarkdownFile(
                    `${selectedBriefing.company_name.toLowerCase().replace(/\s+/g, "-")}-briefing.md`,
                    selectedBriefing.briefing_markdown
                  )
                }
                className="inline-flex items-center gap-1.5 rounded-xl border border-slate-700/80 bg-slate-900 px-2.5 py-1.5 text-xs font-medium text-slate-300 hover:border-slate-600 hover:text-white"
              >
                <Download className="h-3.5 w-3.5" />
                <span>Export .md</span>
              </button>

              <button
                type="button"
                onClick={() => handleDelete(selectedBriefing.id)}
                className="inline-flex items-center gap-1 rounded-xl border border-rose-500/20 bg-rose-500/10 px-2.5 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/20"
                title="Delete briefing"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          {/* Sources Strip */}
          {selectedBriefing.sources.length > 0 && (
            <div className="border-b border-slate-800/80 bg-slate-950/30 px-5 py-2.5">
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="mr-1 inline-flex items-center gap-1 text-[11px] font-medium text-slate-400">
                  <Globe className="h-3 w-3 text-indigo-400" />
                  Sources:
                </span>
                {selectedBriefing.sources.slice(0, 6).map((src) => (
                  <button
                    key={src.url}
                    type="button"
                    onClick={() => openExternalUrl(src.url)}
                    className="inline-flex max-w-[220px] items-center gap-1 rounded-lg border border-slate-800 bg-slate-900/90 px-2 py-0.5 text-[11px] text-slate-300 transition hover:border-indigo-500/50 hover:text-indigo-200"
                    title={`${src.title} (${src.fetched ? "Full page read" : "Search snippet"})`}
                  >
                    <span
                      className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                        src.fetched ? "bg-emerald-400" : "bg-slate-500"
                      }`}
                    />
                    <span className="truncate">{src.title}</span>
                    <ExternalLink className="h-2.5 w-2.5 shrink-0 opacity-60" />
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Briefing Body */}
          <div className="p-5">
            {editing ? (
              <div className="space-y-3">
                <textarea
                  value={editMarkdown}
                  onChange={(e) => setEditMarkdown(e.target.value)}
                  rows={20}
                  className="w-full rounded-xl border border-slate-700/80 bg-slate-950 p-4 font-mono text-xs leading-relaxed text-slate-200 outline-none focus:border-indigo-500"
                />
                <div className="flex justify-end gap-2">
                  <button
                    type="button"
                    onClick={() => setEditing(false)}
                    className="rounded-xl border border-slate-700 px-3.5 py-2 text-xs text-slate-300 hover:bg-slate-800"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    onClick={handleSaveEdit}
                    disabled={savingEdit}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-500 disabled:opacity-50"
                  >
                    {savingEdit ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : (
                      <Save className="h-3.5 w-3.5" />
                    )}
                    <span>Save Changes</span>
                  </button>
                </div>
              </div>
            ) : (
              <MarkdownView content={selectedBriefing.briefing_markdown} />
            )}
          </div>
        </section>
      )}
    </div>
  );
}
