import { create } from "zustand";

export type LlmProviderKind = "ollama" | "openai_compat" | "anthropic";

export type ProviderSettings = {
  kind: LlmProviderKind;
  base_url: string;
  api_key: string;
  model: string;
};

type SettingsState = {
  agent: ProviderSettings;
  title: ProviderSettings;
  abstract: ProviderSettings;
  fulltext: ProviderSettings;
  setAgent: (s: Partial<ProviderSettings>) => void;
};

const defaultOllama: ProviderSettings = {
  kind: "ollama",
  base_url: "http://localhost:11434",
  api_key: "",
  model: "gemma3:4b",
};

export const useSettingsStore = create<SettingsState>((set) => ({
  agent: { ...defaultOllama, model: "gemma3:12b" },
  title: { ...defaultOllama },
  abstract: { ...defaultOllama, model: "gemma3:12b" },
  fulltext: { ...defaultOllama, model: "gemma3:12b" },
  setAgent: (s) => set((state) => ({ agent: { ...state.agent, ...s } })),
}));
