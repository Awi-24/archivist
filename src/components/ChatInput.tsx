import { useState } from "react";
import { Send } from "lucide-react";
import { invoke, Channel } from "@tauri-apps/api/core";
import { useParams } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useChatStore } from "@/stores/chatStore";
import type { AgentEvent } from "@/types/events";

export function ChatInput() {
  const { id: reviewId } = useParams<{ id: string }>();
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const initStreaming = useChatStore((s) => s.initStreaming);
  const applyEvent = useChatStore((s) => s._applyEvent);
  const reloadMessages = useChatStore((s) => s.reloadMessages);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!text.trim() || !reviewId || sending) return;

    const userText = text.trim();
    setText("");
    setSending(true);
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

  return (
    <form onSubmit={handleSubmit} className="border-t p-4">
      <div className="mx-auto flex max-w-3xl gap-2">
        <Input
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Descreva sua revisão sistemática…"
          className="flex-1"
          disabled={sending}
        />
        <Button type="submit" size="icon" disabled={sending || !text.trim()}>
          <Send className="h-4 w-4" />
        </Button>
      </div>
    </form>
  );
}
