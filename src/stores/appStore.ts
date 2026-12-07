import { create } from "zustand";
import {
  clearProviderApiKey,
  deleteCompanyBriefing,
  deleteWhisperModel,
  downloadWhisperModel,
  generateCompanyResearch,
  getCompactMode,
  getProviderCatalog,
  listWhisperModels,
  loadAIConfig,
  loadCareerProfile,
  loadCompanyResearch,
  organizeCareerWithAI,
  saveAIConfig,
  saveCareerProfile,
  saveSttConfig,
  setActiveCompanyBriefing,
  setCompactMode,
  testAIConnection,
  updateCompanyBriefing,
} from "../lib/tauri";
import type {
  AIConfigView,
  CareerProfile,
  CompanyResearchStore,
  GenerateCompanyResearchInput,
  GenerateCompanyResearchResult,
  NavTab,
  OrganizeCareerInput,
  OrganizeCareerResult,
  ProviderKind,
  ProviderMetadata,
  SaveAIConfigInput,
  SaveCareerInput,
  SttEngine,
  TestConnectionInput,
  TestConnectionResult,
  UpdateBriefingInput,
  WhisperModelStatus,
} from "../lib/types";

interface AppState {
  initialized: boolean;
  loading: boolean;
  error: string | null;
  activeTab: NavTab;
  compactMode: boolean;
  catalog: ProviderMetadata[];
  aiConfig: AIConfigView | null;
  whisperModels: WhisperModelStatus[];
  careerProfile: CareerProfile | null;
  companyStore: CompanyResearchStore;
  init: () => Promise<void>;
  setActiveTab: (tab: NavTab) => void;
  toggleCompactMode: () => Promise<void>;
  saveConfig: (input: SaveAIConfigInput) => Promise<void>;
  clearApiKey: (provider: ProviderKind) => Promise<void>;
  testConnection: (input: TestConnectionInput) => Promise<TestConnectionResult>;
  saveStt: (engine: SttEngine, localModel: string) => Promise<void>;
  downloadModel: (modelId: string) => Promise<void>;
  deleteModel: (modelId: string) => Promise<void>;
  saveCareer: (input: SaveCareerInput) => Promise<CareerProfile>;
  organizeCareer: (input: OrganizeCareerInput) => Promise<OrganizeCareerResult>;
  generateCompany: (
    input: GenerateCompanyResearchInput
  ) => Promise<GenerateCompanyResearchResult>;
  updateBriefing: (input: UpdateBriefingInput) => Promise<void>;
  setActiveCompany: (id: string | null) => Promise<void>;
  deleteCompany: (id: string) => Promise<void>;
}

export const useAppStore = create<AppState>((set, get) => ({
  initialized: false,
  loading: false,
  error: null,
  activeTab: "ai_setup",
  compactMode: false,
  catalog: [],
  aiConfig: null,
  whisperModels: [],
  careerProfile: null,
  companyStore: { active_id: null, briefings: [] },

  init: async () => {
    if (get().initialized) return;
    set({ loading: true, error: null });
    try {
      const [
        catalog,
        aiConfig,
        compactMode,
        careerProfile,
        companyStore,
        whisperModels,
      ] = await Promise.all([
        getProviderCatalog(),
        loadAIConfig(),
        getCompactMode(),
        loadCareerProfile(),
        loadCompanyResearch(),
        listWhisperModels(),
      ]);
      set({
        catalog,
        aiConfig,
        compactMode,
        careerProfile,
        companyStore,
        whisperModels,
        initialized: true,
        loading: false,
      });
    } catch (err) {
      set({
        error: err instanceof Error ? err.message : String(err),
        loading: false,
        initialized: true,
      });
    }
  },

  setActiveTab: (tab) => set({ activeTab: tab }),

  toggleCompactMode: async () => {
    const next = !get().compactMode;
    try {
      const confirmed = await setCompactMode(next);
      set({ compactMode: confirmed });
    } catch (err) {
      set({ error: err instanceof Error ? err.message : String(err) });
    }
  },

  saveConfig: async (input) => {
    const updated = await saveAIConfig(input);
    set({ aiConfig: updated, error: null });
  },

  clearApiKey: async (provider) => {
    const updated = await clearProviderApiKey(provider);
    set({ aiConfig: updated, error: null });
  },

  testConnection: async (input) => {
    const result = await testAIConnection(input);
    if (result.ok) {
      try {
        const refreshed = await loadAIConfig();
        set({ aiConfig: refreshed });
      } catch {
        // Non-fatal refresh error
      }
    }
    return result;
  },

  saveCareer: async (input) => {
    const saved = await saveCareerProfile(input);
    set({ careerProfile: saved, error: null });
    return saved;
  },

  organizeCareer: async (input) => {
    return organizeCareerWithAI(input);
  },

  generateCompany: async (input) => {
    const result = await generateCompanyResearch(input);
    set({ companyStore: result.store, error: null });
    return result;
  },

  updateBriefing: async (input) => {
    const updatedStore = await updateCompanyBriefing(input);
    set({ companyStore: updatedStore, error: null });
  },

  setActiveCompany: async (id) => {
    const updatedStore = await setActiveCompanyBriefing(id);
    set({ companyStore: updatedStore, error: null });
  },

  deleteCompany: async (id) => {
    const updatedStore = await deleteCompanyBriefing(id);
    set({ companyStore: updatedStore, error: null });
  },

  saveStt: async (engine, localModel) => {
    const updated = await saveSttConfig(engine, localModel);
    set({ aiConfig: updated, error: null });
  },

  downloadModel: async (modelId) => {
    const updated = await downloadWhisperModel(modelId);
    set({ whisperModels: updated, error: null });
  },

  deleteModel: async (modelId) => {
    const updated = await deleteWhisperModel(modelId);
    set({ whisperModels: updated, error: null });
  },
}));
