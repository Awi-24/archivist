import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { useProjectPanelStore } from "@/stores/projectPanelStore";

export type ScreeningPhase = "title" | "abstract" | "fulltext";

export type PairReviewPaper = {
  id: string;
  title: string;
  authors: string;
  year?: number | null;
  abstract_text?: string | null;
  doi?: string | null;
  pdf_path?: string | null;
  screening_state: string;
  exclusion_phase?: string | null;
  exclusion_reason?: string | null;
};

export type PairReviewItem = {
  paper: PairReviewPaper;
  ai_decision?: string | null;
  ai_rationale?: string | null;
  ai_model?: string | null;
  human_decision?: string | null;
  human_rationale?: string | null;
};

type PairReviewState = {
  reviewId: string | null;
  phase: ScreeningPhase;
  items: PairReviewItem[];
  pendingCount: number;
  loading: boolean;
  decidingId: string | null;
  setReviewId: (id: string) => void;
  setPhase: (phase: ScreeningPhase) => void;
  load: () => Promise<void>;
  refreshPendingCount: () => Promise<void>;
  decide: (paperId: string, decision: "include" | "exclude", rationale?: string) => Promise<void>;
  openWindow: () => Promise<void>;
};

export const usePairReviewStore = create<PairReviewState>((set, get) => ({
  reviewId: null,
  phase: "title",
  items: [],
  pendingCount: 0,
  loading: false,
  decidingId: null,

  setReviewId: (id) => set({ reviewId: id }),

  setPhase: (phase) => {
    set({ phase });
    void get().load();
  },

  refreshPendingCount: async () => {
    const { reviewId } = get();
    if (!reviewId) return;
    try {
      const pendingCount = await invoke<number>("count_pair_review_pending", { reviewId });
      set({ pendingCount });
    } catch (e) {
      console.error("count_pair_review_pending", e);
    }
  },

  load: async () => {
    const { reviewId, phase } = get();
    if (!reviewId) return;
    set({ loading: true });
    try {
      const items = await invoke<PairReviewItem[]>("list_pair_review", {
        reviewId,
        phase,
      });
      const pendingInPhase = items.filter((i) => !i.human_decision && i.ai_decision).length;
      set({ items });
      void get().refreshPendingCount();
      if (pendingInPhase === 0) {
        // keep global pendingCount from refreshPendingCount
      }
    } catch (e) {
      console.error("list_pair_review", e);
      set({ items: [] });
    } finally {
      set({ loading: false });
    }
  },

  decide: async (paperId, decision, rationale) => {
    const { phase } = get();
    set({ decidingId: paperId });
    try {
      await invoke("set_human_screening_decision", {
        paperId,
        phase,
        decision,
        rationale: rationale ?? null,
      });
      await get().load();
      await useProjectPanelStore.getState().refreshAll();
    } catch (e) {
      console.error("set_human_screening_decision", e);
    } finally {
      set({ decidingId: null });
    }
  },

  openWindow: async () => {
    const { reviewId, phase } = get();
    if (!reviewId) return;
    try {
      await invoke("open_pair_review_window", { reviewId, phase });
    } catch (e) {
      console.error("open_pair_review_window", e);
    }
  },
}));
