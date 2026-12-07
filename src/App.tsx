import { useEffect } from "react";
import { Loader2 } from "lucide-react";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import { CareerProfile } from "./pages/CareerProfile";
import { CompanyResearch } from "./pages/CompanyResearch";
import { InterviewRoom } from "./pages/InterviewRoom";
import { SetupAI } from "./pages/SetupAI";
import { useAppStore } from "./stores/appStore";

export function App() {
  const { init, loading, initialized, activeTab, compactMode } = useAppStore();

  useEffect(() => {
    void init();
  }, [init]);

  return (
    <div
      className={`flex h-screen w-screen overflow-hidden bg-slate-950 text-slate-100 ${
        compactMode ? "flex-col" : "flex-row"
      }`}
    >
      <Sidebar />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <TopBar />

        <main className="flex-1 overflow-y-auto px-5 py-5">
          {!initialized || loading ? (
            <div className="flex h-full items-center justify-center gap-2 text-sm text-slate-400">
              <Loader2 className="h-4 w-4 animate-spin text-indigo-400" />
              <span>Loading Interview Helper...</span>
            </div>
          ) : (
            <>
              {activeTab === "ai_setup" && <SetupAI />}
              {activeTab === "career" && <CareerProfile />}
              {activeTab === "company" && <CompanyResearch />}
              {/* Keep InterviewRoom mounted so an active live session persists if user checks another tab */}
              <div className={activeTab === "interview" ? "h-full" : "hidden"}>
                <InterviewRoom />
              </div>
            </>
          )}
        </main>
      </div>
    </div>
  );
}

export default App;
