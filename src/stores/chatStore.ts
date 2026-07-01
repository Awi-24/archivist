import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { normalizeMessages, type RawMessage } from "@/lib/messages";
import type { ContentBlock, Message, StreamingMessage, UiBlock } from "@/types/messages";
import type { AgentEvent } from "@/types/events";
import { usePipelineLogStore } from "@/stores/pipelineLogStore";
import { funnelFromPrismaBlock, MONITOR_REFRESH_TOOLS, useProjectPanelStore } from "@/stores/projectPanelStore";
import { usePairReviewStore } from "@/stores/pairReviewStore";

type ChatState = {
  messages: Message[];
  streaming: StreamingMessage | null;
  setMessages: (messages: Message[] | RawMessage[]) => void;
  appendUserMessage: (review_id: string, text: string) => void;
  initStreaming: (review_id: string) => void;
  reloadMessages: (review_id: string) => Promise<void>;
  resolveChoice: (message_id: string, prompt_id: string, answer: string) => void;
  _applyEvent: (event: AgentEvent) => void;
};

export const useChatStore = create<ChatState>((set, get) => ({
  messages: [],
  streaming: null,

  setMessages: (messages) =>
    set({
      messages: messages.length > 0 && typeof (messages[0] as RawMessage).blocks === "string"
        ? normalizeMessages(messages as RawMessage[])
        : (messages as Message[]),
    }),

  appendUserMessage: (review_id, text) => {
    const messages = get().messages;
    const userMsg: Message = {
      id: crypto.randomUUID(),
      review_id,
      role: "user",
      turn_index: messages.length,
      blocks: [{ type: "text", text }],
      created_at: new Date().toISOString(),
    };
    set({ messages: [...messages, userMsg] });
  },

  initStreaming: (review_id) => {
    set({
      streaming: {
        id: crypto.randomUUID(),
        review_id,
        role: "assistant",
        turn_index: -1,
        blocks: [],
        is_streaming: true,
        turn_id: "",
      },
    });
  },

  resolveChoice: (message_id, prompt_id, answer) => {
    const patchBlocks = (blocks: ContentBlock[]) =>
      blocks.map((b) =>
        b.type === "multi_choice" && b.prompt_id === prompt_id ? { ...b, selected: answer } : b,
      );

    const streaming = get().streaming;
    if (streaming && streaming.id === message_id) {
      set({ streaming: { ...streaming, blocks: patchBlocks(streaming.blocks) } });
      return;
    }

    const messages = get().messages.map((m) =>
      m.id === message_id ? { ...m, blocks: patchBlocks(m.blocks) } : m,
    );
    set({ messages });
  },

  reloadMessages: async (review_id) => {
    try {
      const raw = await invoke<RawMessage[]>("cmd_list_messages", { reviewId: review_id });
      set({ messages: normalizeMessages(raw), streaming: null });
    } catch (e) {
      console.error("reloadMessages failed", e);
      set({ streaming: null });
    }
  },

  _applyEvent: (event) => {
    switch (event.type) {
      case "text_delta": {
        const streaming = get().streaming;
        if (!streaming) return;
        const blocks = [...streaming.blocks];
        const last = blocks[blocks.length - 1];
        if (last?.type === "text") {
          blocks[blocks.length - 1] = { type: "text", text: last.text + event.delta };
        } else {
          blocks.push({ type: "text", text: event.delta });
        }
        set({ streaming: { ...streaming, blocks } });
        break;
      }

      case "tool_call_started": {
        if (event.tool_name === "ask_user") break;
        const streaming = get().streaming;
        if (!streaming) return;
        const newBlock: ContentBlock = {
          type: "tool_call",
          tool_call_id: event.tool_call_id,
          tool_name: event.tool_name,
          input: event.input,
          status: "running",
          progress_label: "Starting…",
        };
        set({ streaming: { ...streaming, blocks: [...streaming.blocks, newBlock] } });
        break;
      }

      case "tool_progress": {
        const streaming = get().streaming;
        if (!streaming) return;
        const blocks = streaming.blocks.map((b) =>
          b.type === "tool_call" && b.tool_call_id === event.tool_call_id
            ? { ...b, progress_label: event.progress_label }
            : b,
        );
        set({ streaming: { ...streaming, blocks } });
        break;
      }

      case "tool_call_completed": {
        const streaming = get().streaming;
        if (!streaming) return;

        const ui = event.ui_block as ContentBlock | undefined;
        if (ui?.type === "multi_choice") {
          const blocks = streaming.blocks.map((b) =>
            b.type === "multi_choice" && b.prompt_id === ui.prompt_id
              ? { ...b, selected: ui.selected ?? event.summary }
              : b,
          );
          set({ streaming: { ...streaming, blocks } });
          break;
        }

        const isError =
          event.summary.startsWith("Error:") || event.summary.includes("blocked:");
        const toolBlock = streaming.blocks.find(
          (b) => b.type === "tool_call" && b.tool_call_id === event.tool_call_id,
        );
        const toolName = toolBlock?.type === "tool_call" ? toolBlock.tool_name : undefined;
        const blocks = streaming.blocks.map((b) =>
          b.type === "tool_call" && b.tool_call_id === event.tool_call_id
            ? {
                ...b,
                status: (isError ? "error" : "completed") as "error" | "completed",
                summary: event.summary,
                ui_block: event.ui_block as UiBlock | undefined,
                progress_label: undefined,
              }
            : b,
        );
        set({ streaming: { ...streaming, blocks } });

        if (ui?.type === "prisma_funnel") {
          useProjectPanelStore.getState().setFunnel(funnelFromPrismaBlock(ui));
          void useProjectPanelStore.getState().refreshPapers();
        } else if (ui?.type === "paper_batch") {
          void useProjectPanelStore.getState().refreshAll();
        }

        if (toolName && MONITOR_REFRESH_TOOLS.has(toolName)) {
          void useProjectPanelStore.getState().refreshAll();
        }
        if (toolName?.startsWith("screen_")) {
          void usePairReviewStore.getState().refreshPendingCount();
          void usePairReviewStore.getState().load();
        }
        break;
      }

      case "pipeline_log": {
        usePipelineLogStore.getState().append({
          phase: event.phase,
          level: event.level,
          message: event.message,
          paper_id: event.paper_id,
        });
        useProjectPanelStore.getState().scheduleRefreshFiles();
        if (event.phase === "fetch_pdfs" || event.phase.endsWith("_screen")) {
          void useProjectPanelStore.getState().refreshPapers();
        }
        break;
      }

      case "turn_completed": {
        const streaming = get().streaming;
        if (!streaming) return;
        const assistantMsg: Message = {
          id: event.turn_id,
          review_id: streaming.review_id,
          role: "assistant",
          turn_index: streaming.turn_index >= 0 ? streaming.turn_index : get().messages.length,
          blocks: event.blocks.length > 0 ? event.blocks : streaming.blocks,
          created_at: new Date().toISOString(),
        };
        const withoutDup = get().messages.filter((m) => m.id !== event.turn_id);
        set({ messages: [...withoutDup, assistantMsg], streaming: null });
        void useProjectPanelStore.getState().refreshAll();
        void usePairReviewStore.getState().refreshPendingCount();
        break;
      }

      case "ask_user": {
        const streaming = get().streaming;
        if (!streaming) return;
        const newBlock: ContentBlock = {
          type: "multi_choice",
          prompt_id: event.prompt_id,
          question: event.question,
          choices: event.choices,
        };
        set({ streaming: { ...streaming, blocks: [...streaming.blocks, newBlock] } });
        break;
      }

      case "error": {
        console.error("Agent error:", event.message);
        set({ streaming: null });
        break;
      }

      default:
        break;
    }
  },
}));
