import { create } from "zustand";

export type PipelineLogEntry = {
  phase: string;
  level: string;
  message: string;
  paper_id?: string;
  ts: string;
};

type PipelineLogState = {
  lines: PipelineLogEntry[];
  append: (entry: Omit<PipelineLogEntry, "ts">) => void;
  clear: () => void;
};

export const usePipelineLogStore = create<PipelineLogState>((set) => ({
  lines: [],
  append: (entry) =>
    set((s) => ({
      lines: [...s.lines, { ...entry, ts: new Date().toISOString() }].slice(-200),
    })),
  clear: () => set({ lines: [] }),
}));
