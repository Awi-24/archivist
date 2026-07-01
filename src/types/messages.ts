export type PaperSummary = {
  paper_id: string;
  title: string;
  decision?: "include" | "exclude" | "maybe";
};

export type PaperCounts = {
  identified: number;
  det_passed: number;
  title_passed: number;
  abstract_passed: number;
  pdf_downloaded: number;
  fulltext_passed: number;
  included: number;
  excluded: number;
};

export type ContentBlock =
  | { type: "text"; text: string }
  | {
      type: "tool_call";
      tool_call_id: string;
      tool_name: string;
      input: unknown;
      status: "running" | "completed" | "error";
      progress_label?: string;
      summary?: string;
      ui_block?: UiBlock;
    }
  | {
      type: "multi_choice";
      prompt_id: string;
      question: string;
      choices: string[];
      selected?: string;
    }
  | {
      type: "prisma_funnel";
      identified: number;
      awaiting_filter?: number;
      after_det_filter?: number;
      excluded?: number;
      title_screened: number;
      abstract_screened: number;
      full_text_reviewed: number;
      included: number;
    }
  | {
      type: "paper_card";
      paper_id: string;
      title: string;
      authors: string[];
      year?: number;
      abstract_text: string;
      decision?: "include" | "exclude" | "maybe";
      exclusion_reason?: string;
    }
  | {
      type: "paper_batch";
      papers: PaperSummary[];
      total: number;
      new_count?: number;
      label?: string;
    }
  | {
      type: "checkpoint";
      checkpoint_id: string;
      label: string;
      paper_counts: PaperCounts;
      created_at: string;
    }
  | { type: "report"; path: string; title: string; preview: string };

export type UiBlock = Extract<
  ContentBlock,
  { type: "prisma_funnel" | "paper_card" | "paper_batch" | "report" | "checkpoint" }
>;

export type Message = {
  id: string;
  review_id: string;
  role: "user" | "assistant";
  turn_index: number;
  blocks: ContentBlock[];
  created_at: string;
};

export type StreamingMessage = Omit<Message, "created_at"> & {
  is_streaming: true;
  turn_id: string;
};
