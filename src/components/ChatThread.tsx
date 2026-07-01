import { useEffect, useMemo, useRef } from "react";
import { useChatStore } from "@/stores/chatStore";
import { useT } from "@/i18n";
import { expandThread } from "@/lib/threadLayout";
import { ContentBlockRenderer } from "@/components/chat/ContentBlockRenderer";
import { AgentPromptCard } from "@/components/chat/AgentPromptCard";
import { MessageBubble } from "@/components/chat/MessageBubble";
import { MarkdownContent } from "@/components/MarkdownContent";
import type { Message, StreamingMessage } from "@/types/messages";

function activeMultiChoicePromptId(all: (Message | StreamingMessage)[]): string | null {
  for (let i = all.length - 1; i >= 0; i--) {
    const blocks = all[i].blocks;
    for (let j = blocks.length - 1; j >= 0; j--) {
      const b = blocks[j];
      if (b.type === "multi_choice" && !b.selected) return b.prompt_id;
    }
  }
  return null;
}

export function ChatThread() {
  const { t } = useT();
  const messages = useChatStore((s) => s.messages);
  const streaming = useChatStore((s) => s.streaming);
  const bottomRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  const allMessages = streaming ? [...messages, streaming] : messages;
  const activePromptId = useMemo(() => activeMultiChoicePromptId(allMessages), [allMessages]);
  const threadItems = useMemo(
    () => expandThread(allMessages, activePromptId),
    [allMessages, activePromptId],
  );

  useEffect(() => {
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    bottomRef.current?.scrollIntoView({ behavior: reduced ? "auto" : "smooth" });
  }, [threadItems]);

  return (
    <div ref={scrollRef} className="flex-1 min-h-0 basis-0 overflow-y-auto scrollbar-hidden">
      <div className="p-2 sm:p-4">
        {allMessages.length === 0 ? (
          <div className="flex min-h-[min(40vh,24rem)] items-center justify-center px-2 text-center text-muted-foreground">
            <div className="max-w-sm stack-section">
              <p className="font-serif text-base font-medium text-foreground sm:text-lg">{t("chat.emptyTitle")}</p>
              <p className="font-mono text-xs sm:text-sm">{t("chat.emptyDesc")}</p>
            </div>
          </div>
        ) : (
          <div className="mx-auto w-full min-w-0 max-w-3xl space-y-3 sm:space-y-4">
            {threadItems.map((item, idx) => {
              if (item.kind === "assistant") {
                if (item.blocks.length === 0) return null;
                return (
                  <MessageBubble key={`asst-${item.messageId}-${idx}`} role="assistant">
                    {item.blocks.map((block, i) => (
                      <ContentBlockRenderer
                        key={i}
                        block={block}
                        i={i}
                        messageId={item.messageId}
                      />
                    ))}
                  </MessageBubble>
                );
              }

              if (item.kind === "prompt") {
                return (
                  <AgentPromptCard
                    key={`prompt-${item.block.prompt_id}`}
                    block={item.block}
                    messageId={item.messageId}
                    isActive={item.isActive}
                  />
                );
              }

              if (item.kind === "user_answer") {
                return (
                  <MessageBubble key={`answer-${item.promptId}`} role="user">
                    <MarkdownContent content={item.text} />
                  </MessageBubble>
                );
              }

              return (
                <MessageBubble key={`user-${item.messageId}`} role="user">
                  {item.blocks.map((block, i) =>
                    block.type === "text" ? (
                      <MarkdownContent key={i} content={block.text} />
                    ) : null,
                  )}
                </MessageBubble>
              );
            })}
            <div ref={bottomRef} />
          </div>
        )}
      </div>
    </div>
  );
}
