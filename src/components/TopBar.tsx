import { Pin, PinOff } from "lucide-react";
import { useAppStore } from "../stores/appStore";
import type { NavTab } from "../lib/types";

const TAB_HEADERS: Record<NavTab, { title: string; subtitle: string }> = {
  ai_setup: {
    title: "AI Provider Setup",
    subtitle: "Connect your preferred AI once to power preparation and live interview help.",
  },
  career: {
    title: "Career Profile",
    subtitle: "Structured career memory so your AI only references your real experience.",
  },
  company: {
    title: "Company & Role Research",
    subtitle: "Generate a 1-page briefing and tailored HR & Technical interviewer questions.",
  },
  interview: {
    title: "Interview Room",
    subtitle: "Configure audio channels, interview mode, and start real-time coaching.",
  },
};

export function TopBar() {
  const { activeTab, compactMode, toggleCompactMode } = useAppStore();
  const meta = TAB_HEADERS[activeTab];

  return (
    <header className="flex items-center justify-between gap-3 border-b border-slate-800/80 bg-slate-950/80 px-5 py-3.5 backdrop-blur">
      <div className="min-w-0">
        <h2 className="truncate text-base font-semibold text-white">
          {meta.title}
        </h2>
        {!compactMode && (
          <p className="truncate text-xs text-slate-400">{meta.subtitle}</p>
        )}
      </div>

      <button
        onClick={toggleCompactMode}
        className={`inline-flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
          compactMode
            ? "bg-indigo-600 text-white shadow-sm shadow-indigo-500/30 hover:bg-indigo-500"
            : "border border-slate-700/80 bg-slate-900 text-slate-300 hover:border-slate-600 hover:bg-slate-800 hover:text-white"
        }`}
        title="Toggle a compact floating window pinned above your video call"
      >
        {compactMode ? (
          <>
            <PinOff className="h-3.5 w-3.5" />
            <span>Exit Compact</span>
          </>
        ) : (
          <>
            <Pin className="h-3.5 w-3.5" />
            <span>Compact / Always on Top</span>
          </>
        )}
      </button>
    </header>
  );
}
