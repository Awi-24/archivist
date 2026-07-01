import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { applySkinToDocument, isSkin, type Skin } from "@/lib/skins";

type ThemeState = {
  skin: Skin;
  ready: boolean;
  init: () => Promise<void>;
  setSkin: (skin: Skin) => Promise<void>;
};

export const useThemeStore = create<ThemeState>((set) => ({
  skin: "default",
  ready: false,

  init: async () => {
    let skin: Skin = "default";
    try {
      const stored = localStorage.getItem("ui.skin");
      if (isSkin(stored)) skin = stored;
      const fromDb = await invoke<string | null>("cmd_get_setting", { key: "ui.skin" });
      if (isSkin(fromDb)) skin = fromDb;
    } catch {
      // web preview
    }
    applySkinToDocument(skin);
    set({ skin, ready: true });
  },

  setSkin: async (skin: Skin) => {
    applySkinToDocument(skin);
    set({ skin });
    localStorage.setItem("ui.skin", skin);
    try {
      await invoke("cmd_set_setting", { key: "ui.skin", value: skin });
    } catch {
      // ignore
    }
  },
}));

export type { Skin };
