import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";

type ProjectState = {
  currentProjectDir: string | null;
  ready: boolean;
  init: () => Promise<void>;
  setCurrentProjectDir: (dir: string | null) => Promise<void>;
  openProjectFolder: (dir: string) => Promise<string>;
};

export const useProjectStore = create<ProjectState>((set) => ({
  currentProjectDir: null,
  ready: false,

  init: async () => {
    let dir: string | null = null;
    try {
      const stored = localStorage.getItem("ui.current_project_dir");
      if (stored) dir = stored;
      const fromDb = await invoke<string | null>("cmd_get_setting", { key: "ui.current_project_dir" });
      if (fromDb?.trim()) dir = fromDb;
    } catch {
      // web preview
    }
    set({ currentProjectDir: dir, ready: true });
  },

  setCurrentProjectDir: async (dir) => {
    set({ currentProjectDir: dir });
    try {
      if (dir) {
        localStorage.setItem("ui.current_project_dir", dir);
        await invoke("cmd_set_setting", { key: "ui.current_project_dir", value: dir });
      } else {
        localStorage.removeItem("ui.current_project_dir");
        await invoke("cmd_set_setting", { key: "ui.current_project_dir", value: "" });
      }
    } catch {
      // ignore
    }
  },

  openProjectFolder: async (dir) => {
    const normalized = await invoke<string>("ensure_project_scaffold", { projectDir: dir });
    await useProjectStore.getState().setCurrentProjectDir(normalized);
    return normalized;
  },
}));
