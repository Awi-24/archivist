export type Skin =
  | "default"
  | "dark"
  | "nord"
  | "dracula"
  | "catppuccin"
  | "gruvbox"
  | "tokyo-night"
  | "rose-pine"
  | "solarized"
  | "one-dark"
  | "github-dark"
  | "everforest"
  | "kanagawa";

export type SkinMeta = {
  id: Skin;
  dark: boolean;
};

export const SKINS: SkinMeta[] = [
  { id: "default", dark: false },
  { id: "dark", dark: true },
  { id: "nord", dark: true },
  { id: "dracula", dark: true },
  { id: "catppuccin", dark: true },
  { id: "gruvbox", dark: true },
  { id: "tokyo-night", dark: true },
  { id: "rose-pine", dark: true },
  { id: "solarized", dark: true },
  { id: "one-dark", dark: true },
  { id: "github-dark", dark: true },
  { id: "everforest", dark: true },
  { id: "kanagawa", dark: true },
];

export const SKIN_IDS = SKINS.map((s) => s.id);

export function isSkin(v: string | null | undefined): v is Skin {
  return SKIN_IDS.includes(v as Skin);
}

export function applySkinToDocument(skin: Skin) {
  const root = document.documentElement;
  if (skin === "default") {
    root.removeAttribute("data-theme");
    root.style.colorScheme = "light";
  } else {
    root.setAttribute("data-theme", skin);
    const meta = SKINS.find((s) => s.id === skin);
    root.style.colorScheme = meta?.dark ? "dark" : "light";
  }
}

/** Apply before React mounts to avoid theme flash. */
export function bootstrapSkinFromStorage() {
  try {
    const stored = localStorage.getItem("ui.skin");
    if (isSkin(stored)) applySkinToDocument(stored);
  } catch {
    // ignore
  }
}
