import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import type { PaperCounts } from "@/types/messages";

export type PaperRow = {
  id: string;
  title: string;
  screening_state: string;
  doi?: string | null;
  pdf_path?: string | null;
  year?: number | null;
  exclusion_phase?: string | null;
};

export type ProjectFileEntry = {
  path: string;
  relative: string;
  kind: string;
};

type ProjectPanelState = {
  reviewId: string | null;
  projectDir: string | null;
  funnel: PaperCounts | null;
  papers: PaperRow[];
  files: ProjectFileEntry[];
  loading: boolean;
  setContext: (reviewId: string, projectDir: string) => void;
  setFunnel: (funnel: PaperCounts) => void;
  refreshAll: () => Promise<void>;
  refreshPapers: () => Promise<void>;
  refreshFiles: () => Promise<void>;
  scheduleRefreshFiles: () => void;
  openFile: (path: string) => Promise<void>;
};

export const emptyFunnel = (): PaperCounts => ({
  identified: 0,
  det_passed: 0,
  title_passed: 0,
  abstract_passed: 0,
  pdf_downloaded: 0,
  fulltext_passed: 0,
  included: 0,
  excluded: 0,
});

function countState(papers: PaperRow[], state: string): number {
  return papers.filter((p) => p.screening_state === state).length;
}

function countExclPhase(papers: PaperRow[], phase: string): number {
  return papers.filter((p) => p.exclusion_phase === phase).length;
}

/** Recompute funnel card counts from paper rows (mirrors backend prisma_funnel_block). */
export function funnelFromPaperRows(papers: PaperRow[]): PaperCounts {
  const total = papers.length;
  const det_passed = countState(papers, "det_passed");
  const title_passed = countState(papers, "title_passed");
  const abstract_passed = countState(papers, "abstract_passed");
  const included = countState(papers, "included");
  const excluded = countState(papers, "excluded");
  const title_screened =
    title_passed + abstract_passed + included + countExclPhase(papers, "title");
  const abstract_screened =
    abstract_passed + included + countExclPhase(papers, "abstract") + countExclPhase(papers, "fulltext");
  const full_text_reviewed = included + countExclPhase(papers, "fulltext");
  const pdf_downloaded = papers.filter((p) => !!p.pdf_path).length;

  return {
    identified: total,
    det_passed,
    title_passed: title_screened,
    abstract_passed: abstract_screened,
    pdf_downloaded: Math.max(full_text_reviewed, pdf_downloaded),
    fulltext_passed: full_text_reviewed,
    included,
    excluded,
  };
}

let filesRefreshTimer: ReturnType<typeof setTimeout> | null = null;

export const useProjectPanelStore = create<ProjectPanelState>((set, get) => ({
  reviewId: null,
  projectDir: null,
  funnel: null,
  papers: [],
  files: [],
  loading: false,

  setContext: (reviewId, projectDir) => set({ reviewId, projectDir }),

  setFunnel: (funnel) => set({ funnel }),

  refreshPapers: async () => {
    const { reviewId } = get();
    if (!reviewId) return;
    try {
      const papers = await invoke<PaperRow[]>("list_papers", {
        reviewId,
        stateFilter: null,
      });
      set({ papers, funnel: funnelFromPaperRows(papers) });
    } catch (e) {
      console.error("refreshPapers", e);
    }
  },

  refreshFiles: async () => {
    const { projectDir } = get();
    if (!projectDir) return;
    try {
      const files = await invoke<ProjectFileEntry[]>("list_project_files", { projectDir });
      set({ files });
    } catch (e) {
      console.error("refreshFiles", e);
    }
  },

  scheduleRefreshFiles: () => {
    if (filesRefreshTimer) clearTimeout(filesRefreshTimer);
    filesRefreshTimer = setTimeout(() => {
      void get().refreshFiles();
      filesRefreshTimer = null;
    }, 350);
  },

  refreshAll: async () => {
    set({ loading: true });
    await Promise.all([get().refreshPapers(), get().refreshFiles()]);
    set({ loading: false });
  },

  openFile: async (path) => {
    try {
      await invoke("open_project_file", { path });
    } catch (e) {
      console.error("open_project_file", e);
    }
  },
}));

export function funnelFromPrismaBlock(block: {
  identified: number;
  title_screened: number;
  abstract_screened: number;
  full_text_reviewed: number;
  included: number;
}): PaperCounts {
  return {
    identified: block.identified,
    det_passed: 0,
    title_passed: block.title_screened,
    abstract_passed: block.abstract_screened,
    pdf_downloaded: block.full_text_reviewed,
    fulltext_passed: block.full_text_reviewed,
    included: block.included,
    excluded: 0,
  };
}

/** Tools whose completion should refresh the monitor panel immediately. */
export const MONITOR_REFRESH_TOOLS = new Set([
  "search_papers",
  "filter_deterministic",
  "screen_titles",
  "screen_abstracts",
  "screen_fulltext",
  "fetch_pdfs",
  "generate_report",
]);
