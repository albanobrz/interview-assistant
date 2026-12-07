import {
  Briefcase,
  Building2,
  CheckCircle2,
  Cpu,
  Mic,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { useAppStore } from "../stores/appStore";
import type { NavTab } from "../lib/types";

interface NavItem {
  id: NavTab;
  step: number;
  label: string;
  shortLabel: string;
  description: string;
  icon: typeof Cpu;
  phaseBadge?: string;
}

const NAV_ITEMS: NavItem[] = [
  {
    id: "ai_setup",
    step: 1,
    label: "AI Setup",
    shortLabel: "AI",
    description: "Connect your AI model",
    icon: Cpu,
  },
  {
    id: "career",
    step: 2,
    label: "Career Profile",
    shortLabel: "Career",
    description: "Your experience & stories",
    icon: Briefcase,
  },
  {
    id: "company",
    step: 3,
    label: "Company Research",
    shortLabel: "Company",
    description: "Briefing & questions",
    icon: Building2,
  },
  {
    id: "interview",
    step: 4,
    label: "Interview Room",
    shortLabel: "Live",
    description: "Audio & live coaching",
    icon: Mic,
  },
];

export function Sidebar() {
  const {
    activeTab,
    setActiveTab,
    compactMode,
    aiConfig,
    catalog,
    careerProfile,
    companyStore,
  } = useAppStore();

  const activeProviderCfg = aiConfig
    ? aiConfig.providers[aiConfig.active_provider]
    : null;
  const activeProviderMeta = catalog.find(
    (p) => p.id === aiConfig?.active_provider
  );
  const isAiReady = Boolean(
    activeProviderCfg &&
      (activeProviderCfg.verified ||
        activeProviderCfg.has_api_key ||
        !activeProviderMeta?.requires_api_key)
  );
  const activeCompany = companyStore.briefings.find(
    (b) => b.id === companyStore.active_id
  );

  function isStepComplete(id: NavTab): boolean {
    if (id === "ai_setup") return isAiReady;
    if (id === "career") return Boolean(careerProfile?.is_customized);
    if (id === "company") return Boolean(activeCompany);
    return false;
  }

  if (compactMode) {
    return (
      <nav className="flex items-center gap-1 border-b border-slate-800/90 bg-slate-900/90 px-2 py-2">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setActiveTab(item.id)}
              className={`flex flex-1 items-center justify-center gap-1.5 rounded-lg px-2 py-1.5 text-xs font-medium transition ${
                active
                  ? "bg-indigo-600 text-white shadow-sm"
                  : "text-slate-400 hover:bg-slate-800 hover:text-slate-200"
              }`}
              title={item.label}
            >
              <Icon className="h-3.5 w-3.5" />
              <span>{item.shortLabel}</span>
            </button>
          );
        })}
      </nav>
    );
  }

  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-slate-800/80 bg-slate-900/60">
      {/* Brand */}
      <div className="flex items-center gap-3 border-b border-slate-800/80 px-5 py-4">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-indigo-500 to-violet-600 shadow-lg shadow-indigo-500/20">
          <Sparkles className="h-5 w-5 text-white" />
        </div>
        <div>
          <h1 className="text-sm font-semibold tracking-tight text-white">
            Interview Helper
          </h1>
          <p className="text-[11px] text-slate-400">Open-Source Companion</p>
        </div>
      </div>

      {/* Navigation steps */}
      <nav className="flex-1 space-y-1.5 p-3">
        <p className="px-2 pb-1 text-[11px] font-semibold tracking-wider text-slate-500 uppercase">
          Workflow
        </p>
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              onClick={() => setActiveTab(item.id)}
              className={`group flex w-full items-start gap-3 rounded-xl px-3 py-2.5 text-left transition ${
                active
                  ? "bg-indigo-600/15 text-white ring-1 ring-indigo-500/40"
                  : "text-slate-400 hover:bg-slate-800/70 hover:text-slate-200"
              }`}
            >
              <div
                className={`mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg transition ${
                  active
                    ? "bg-indigo-600 text-white"
                    : "bg-slate-800/90 text-slate-400 group-hover:text-slate-200"
                }`}
              >
                <Icon className="h-4 w-4" />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate text-sm font-medium">
                    {item.step}. {item.label}
                  </span>
                  {item.phaseBadge ? (
                    <span className="rounded-full bg-slate-800 px-1.5 py-0.5 text-[10px] font-medium text-slate-400">
                      {item.phaseBadge}
                    </span>
                  ) : isStepComplete(item.id) ? (
                    <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                  ) : null}
                </div>
                <p className="truncate text-xs text-slate-500">
                  {item.description}
                </p>
              </div>
            </button>
          );
        })}
      </nav>

      {/* Active AI Status Footer */}
      <div className="border-t border-slate-800/80 p-3">
        <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-medium text-slate-400">
              Active AI
            </span>
            <span
              className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium ${
                activeProviderCfg?.verified
                  ? "bg-emerald-500/15 text-emerald-300"
                  : isAiReady
                  ? "bg-amber-500/15 text-amber-300"
                  : "bg-slate-800 text-slate-400"
              }`}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  activeProviderCfg?.verified
                    ? "bg-emerald-400"
                    : isAiReady
                    ? "bg-amber-400"
                    : "bg-slate-500"
                }`}
              />
              {activeProviderCfg?.verified
                ? "Verified"
                : isAiReady
                ? "Configured"
                : "Not Connected"}
            </span>
          </div>
          <p className="mt-1 truncate text-xs font-semibold text-slate-200">
            {activeProviderMeta?.name ?? "Loading..."}
          </p>
          <p className="truncate text-[11px] text-slate-500">
            {activeProviderCfg?.model || "No model selected"}
          </p>
          {activeCompany && (
            <div className="mt-2.5 border-t border-slate-800/80 pt-2">
              <p className="text-[10px] font-medium text-slate-500 uppercase">
                Target Interview
              </p>
              <p className="truncate text-xs font-medium text-indigo-300">
                {activeCompany.company_name}
              </p>
              <p className="truncate text-[11px] text-slate-400">
                {activeCompany.target_role}
              </p>
            </div>
          )}
          <div className="mt-2.5 flex items-center gap-1.5 border-t border-slate-800/80 pt-2 text-[10px] text-slate-500">
            <ShieldCheck className="h-3.5 w-3.5 text-indigo-400" />
            <span>
              Keys:{" "}
              {aiConfig?.storage_backend === "os_keyring"
                ? "OS Keyring"
                : aiConfig?.storage_backend === "local_file"
                ? "Local (0600)"
                : "Preview"}
            </span>
          </div>
        </div>
      </div>
    </aside>
  );
}
