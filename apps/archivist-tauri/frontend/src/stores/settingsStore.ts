import { create } from "zustand";
import type { AppSettings } from "../api/types";

interface SettingsStore {
  settings: AppSettings | null;
  setSettings: (s: AppSettings) => void;
}

export const useSettingsStore = create<SettingsStore>((set) => ({
  settings: null,
  setSettings: (settings) => set({ settings }),
}));
