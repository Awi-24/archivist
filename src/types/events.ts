import type { ContentBlock } from "./messages";

export type AgentEvent =
  | { type: "text_delta"; delta: string }
  | {
      type: "tool_call_started";
      tool_call_id: string;
      tool_name: string;
      input: unknown;
    }
  | {
      type: "tool_progress";
      tool_call_id: string;
      progress_label: string;
    }
  | {
      type: "tool_call_completed";
      tool_call_id: string;
      summary: string;
      ui_block?: ContentBlock;
    }
  | {
      type: "ask_user";
      prompt_id: string;
      question: string;
      choices: string[];
    }
  | {
      type: "turn_completed";
      turn_id: string;
      blocks: ContentBlock[];
    }
  | {
      type: "pipeline_log";
      phase: string;
      level: string;
      message: string;
      paper_id?: string;
    }
  | { type: "error"; message: string };
