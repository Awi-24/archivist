import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import type { ContentBlock, Message, StreamingMessage, UiBlock } from "@/types/messages";
import type { AgentEvent } from "@/types/events";

type ChatState = {
  messages: Message[];
  streaming: StreamingMessage | null;
  setMessages: (messages: Message[]) => void;
  initStreaming: (review_id: string) => void;
  reloadMessages: (review_id: string) => Promise<void>;
  resolveChoice: (message_id: string, prompt_id: string, answer: string) => void;
  _applyEvent: (event: AgentEvent) => void;
};

export const useChatStore = create<ChatState>((set, get) => ({
  messages: [],
  streaming: null,

  setMessages: (messages) => set({ messages }),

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
      const messages = await invoke<Message[]>("cmd_list_messages", { reviewId: review_id });
      set({ messages, streaming: null });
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
        const blocks = streaming.blocks.map((b) =>
          b.type === "tool_call" && b.tool_call_id === event.tool_call_id
            ? {
                ...b,
                status: "completed" as const,
                summary: event.summary,
                ui_block: event.ui_block as UiBlock | undefined,
                progress_label: undefined,
              }
            : b,
        );
        set({ streaming: { ...streaming, blocks } });
        break;
      }

      case "turn_completed": {
        const streaming = get().streaming;
        if (streaming) set({ streaming: { ...streaming, turn_id: event.turn_id } });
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
