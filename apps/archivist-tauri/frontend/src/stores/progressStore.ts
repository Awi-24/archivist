import { create } from "zustand";
import type { FetchProgressEvent, IndexProgressEvent, ScreeningProgressEvent } from "../api/types";

interface ProgressItem {
  id: string;
  label: string;
  status: string;
  phase?: string;
}

interface ProgressStore {
  active: boolean;
  phase: string;
  current: number;
  total: number;
  items: ProgressItem[];
  start: (phase: string) => void;
  stop: () => void;
  addScreeningEvent: (e: ScreeningProgressEvent) => void;
  addFetchEvent: (e: FetchProgressEvent) => void;
  addIndexEvent: (e: IndexProgressEvent) => void;
}

export const useProgressStore = create<ProgressStore>((set) => ({
  active: false,
  phase: "",
  current: 0,
  total: 0,
  items: [],

  start: (phase) => set({ active: true, phase, current: 0, total: 0, items: [] }),
  stop: () => set({ active: false }),

  addScreeningEvent: (e) =>
    set((s) => ({
      current: e.current,
      total: e.total,
      items: [
        { id: `${e.phase}-${e.current}`, label: e.title, status: e.label, phase: e.phase },
        ...s.items,
      ].slice(0, 200),
    })),

  addFetchEvent: (e) =>
    set((s) => ({
      current: e.current,
      total: e.total,
      items: [
        { id: `fetch-${e.current}`, label: e.title, status: e.status },
        ...s.items,
      ].slice(0, 200),
    })),

  addIndexEvent: (e) =>
    set((s) => ({
      current: e.current,
      total: e.total,
      items: [
        { id: `index-${e.current}`, label: e.path, status: e.status },
        ...s.items,
      ].slice(0, 200),
    })),
}));
