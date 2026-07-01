import type { ContentBlock, Message } from "@/types/messages";

/** Backend stores `blocks` as a JSON string; normalize for the UI. */
export type RawMessage = Omit<Message, "blocks" | "role"> & {
  blocks: string | ContentBlock[];
  role: string;
};

export function normalizeMessage(raw: RawMessage): Message {
  let blocks: ContentBlock[];
  if (typeof raw.blocks === "string") {
    try {
      const parsed = JSON.parse(raw.blocks) as unknown;
      blocks = Array.isArray(parsed) ? (parsed as ContentBlock[]) : [];
    } catch {
      blocks = raw.blocks.trim() ? [{ type: "text", text: raw.blocks }] : [];
    }
  } else {
    blocks = raw.blocks ?? [];
  }

  return {
    ...raw,
    role: raw.role === "user" ? "user" : "assistant",
    blocks,
  };
}

export function normalizeMessages(raw: RawMessage[]): Message[] {
  return raw.map(normalizeMessage);
}
