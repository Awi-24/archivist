import { create } from "zustand";

export type ReviewSession = {
  id: string;
  name: string;
  project_dir: string;
  updated_at: string;
};

type SessionState = {
  sessions: ReviewSession[];
  activeId: string | null;
  setSessions: (sessions: ReviewSession[]) => void;
  setActiveId: (id: string | null) => void;
};

export const useSessionStore = create<SessionState>((set) => ({
  sessions: [],
  activeId: null,
  setSessions: (sessions) => set({ sessions }),
  setActiveId: (activeId) => set({ activeId }),
}));
