import { useState } from "react";
import { Send } from "lucide-react";
import { invoke, Channel } from "@tauri-apps/api/core";
import { useParams } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { useChatStore } from "@/stores/chatStore";
import { useT } from "@/i18n";
import type { AgentEvent } from "@/types/events";

export function ChatInput() {
  const { t } = useT();
  const { id: reviewId } = useParams<{ id: string }>();
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const initStreaming = useChatStore((s) => s.initStreaming);
  const appendUserMessage = useChatStore((s) => s.appendUserMessage);
  const applyEvent = useChatStore((s) => s._applyEvent);
  const reloadMessages = useChatStore((s) => s.reloadMessages);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!text.trim() || !reviewId || sending) return;

    const userText = text.trim();
    setText("");
    setSending(true);
    appendUserMessage(reviewId, userText);
    initStreaming(reviewId);

    try {
      const channel = new Channel<AgentEvent>();
      channel.onmessage = applyEvent;

      await invoke<string>("run_turn", {
        reviewId,
        userText,
        tier: null,
        onEvent: channel,
      });
    } catch (e) {
      console.error("run_turn failed", e);
    } finally {
      if (reviewId) await reloadMessages(reviewId);
      setSending(false);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void handleSubmit(e as unknown as React.FormEvent);
    }
  };

  return (
    <form onSubmit={handleSubmit} className="shrink-0 border-t border-border p-2 sm:p-4">
      <div className="mx-auto flex w-full min-w-0 max-w-3xl gap-2">
        <Textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder={t("chat.placeholder")}
          className="max-h-40 min-h-[var(--spacing-control)] flex-1 resize-none"
          disabled={sending}
          rows={1}
        />
        <Button type="submit" size="icon" disabled={sending || !text.trim()}>
          <Send className="h-4 w-4" />
        </Button>
      </div>
    </form>
  );
}
