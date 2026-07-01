import type { ContentBlock, Message, StreamingMessage } from "@/types/messages";

export type ThreadItem =
  | {
      kind: "assistant";
      messageId: string;
      blocks: ContentBlock[];
      isStreaming?: boolean;
    }
  | {
      kind: "prompt";
      messageId: string;
      block: Extract<ContentBlock, { type: "multi_choice" }>;
      isActive: boolean;
    }
  | { kind: "user_answer"; promptId: string; text: string }
  | { kind: "user"; messageId: string; blocks: ContentBlock[] };

function isMultiChoice(b: ContentBlock): b is Extract<ContentBlock, { type: "multi_choice" }> {
  return b.type === "multi_choice";
}

/** Split assistant messages so ask_user prompts and user answers render as separate thread items. */
export function expandMessage(
  msg: Message | StreamingMessage,
  activePromptId: string | null,
): ThreadItem[] {
  if (msg.role === "user") {
    return [{ kind: "user", messageId: msg.id, blocks: msg.blocks }];
  }

  const isStreaming = "is_streaming" in msg && msg.is_streaming;
  const items: ThreadItem[] = [];
  let buffer: ContentBlock[] = [];

  const flushAssistant = () => {
    if (buffer.length === 0) return;
    items.push({
      kind: "assistant",
      messageId: msg.id,
      blocks: [...buffer],
      isStreaming,
    });
    buffer = [];
  };

  for (const block of msg.blocks) {
    if (isMultiChoice(block)) {
      flushAssistant();
      items.push({
        kind: "prompt",
        messageId: msg.id,
        block,
        isActive: !block.selected && block.prompt_id === activePromptId,
      });
      if (block.selected) {
        items.push({ kind: "user_answer", promptId: block.prompt_id, text: block.selected });
      }
      continue;
    }
    buffer.push(block);
  }

  flushAssistant();
  return items;
}

export function expandThread(
  messages: (Message | StreamingMessage)[],
  activePromptId: string | null,
): ThreadItem[] {
  return messages.flatMap((m) => expandMessage(m, activePromptId));
}
