import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { en, type TranslationDict } from "./en";
import { pt } from "./pt";

export type Locale = "en" | "pt";

const dictionaries: Record<Locale, TranslationDict> = { en, pt: pt as TranslationDict };

type LocaleState = {
  locale: Locale;
  ready: boolean;
  init: () => Promise<void>;
  setLocale: (locale: Locale) => Promise<void>;
};

function applyDocumentLocale(locale: Locale) {
  document.documentElement.lang = locale === "pt" ? "pt-BR" : "en";
}

export const useLocaleStore = create<LocaleState>((set) => ({
  locale: "en",
  ready: false,

  init: async () => {
    let locale: Locale = "en";
    try {
      const stored = localStorage.getItem("ui.locale");
      if (stored === "en" || stored === "pt") locale = stored;
      const fromDb = await invoke<string | null>("cmd_get_setting", { key: "ui.locale" });
      if (fromDb === "en" || fromDb === "pt") locale = fromDb;
    } catch {
      // Tauri not available in web preview
    }
    applyDocumentLocale(locale);
    set({ locale, ready: true });
  },

  setLocale: async (locale: Locale) => {
    applyDocumentLocale(locale);
    set({ locale });
    localStorage.setItem("ui.locale", locale);
    try {
      await invoke("cmd_set_setting", { key: "ui.locale", value: locale });
    } catch {
      // ignore in web preview
    }
  },
}));

export function getDict(locale: Locale): TranslationDict {
  return dictionaries[locale];
}

function resolve(obj: Record<string, unknown>, path: string): string {
  const parts = path.split(".");
  let cur: unknown = obj;
  for (const p of parts) {
    if (cur == null || typeof cur !== "object") return path;
    cur = (cur as Record<string, unknown>)[p];
  }
  return typeof cur === "string" ? cur : path;
}

export function formatDate(iso: string, locale: Locale): string {
  try {
    return new Date(iso).toLocaleDateString(locale === "pt" ? "pt-BR" : "en-US", {
      day: "2-digit",
      month: "short",
      year: "numeric",
    });
  } catch {
    return "";
  }
}

export function useT() {
  const locale = useLocaleStore((s) => s.locale);
  const dict = getDict(locale);

  const t = (key: string, params?: Record<string, string | number>): string => {
    let text = resolve(dict as unknown as Record<string, unknown>, key);
    if (params) {
      for (const [k, v] of Object.entries(params)) {
        text = text.replace(`{${k}}`, String(v));
      }
    }
    return text;
  };

  return { t, locale, setLocale: useLocaleStore.getState().setLocale };
}
