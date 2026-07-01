import { create } from "zustand";

const STORAGE_KEY = "ui.projectPanelWidth";
const DEFAULT_WIDTH = 380;
const MIN_W = 280;
const MAX_W = 560;

function loadWidth(): number {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    if (v) {
      const n = Number(v);
      if (!Number.isNaN(n)) return Math.min(MAX_W, Math.max(MIN_W, n));
    }
  } catch {
    // ignore
  }
  return DEFAULT_WIDTH;
}

type LayoutState = {
  sidebarOpen: boolean;
  projectPanelOpen: boolean;
  projectPanelWidth: number;
  setSidebarOpen: (open: boolean) => void;
  toggleSidebar: () => void;
  setProjectPanelOpen: (open: boolean) => void;
  toggleProjectPanel: () => void;
  setProjectPanelWidth: (width: number) => void;
};

export const useLayoutStore = create<LayoutState>((set) => ({
  sidebarOpen: false,
  projectPanelOpen: true,
  projectPanelWidth: loadWidth(),
  setSidebarOpen: (open) => set({ sidebarOpen: open }),
  toggleSidebar: () => set((s) => ({ sidebarOpen: !s.sidebarOpen })),
  setProjectPanelOpen: (open) => set({ projectPanelOpen: open }),
  toggleProjectPanel: () => set((s) => ({ projectPanelOpen: !s.projectPanelOpen })),
  setProjectPanelWidth: (width) => {
    const clamped = Math.min(MAX_W, Math.max(MIN_W, width));
    try {
      localStorage.setItem(STORAGE_KEY, String(clamped));
    } catch {
      // ignore
    }
    set({ projectPanelWidth: clamped });
  },
}));
