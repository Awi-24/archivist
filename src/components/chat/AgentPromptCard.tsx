import { useT } from "@/i18n";
import { MultiChoiceBlock } from "@/components/chat/blocks/MultiChoiceBlock";
import type { ContentBlock } from "@/types/messages";

export function AgentPromptCard({
  block,
  messageId,
  isActive,
}: {
  block: Extract<ContentBlock, { type: "multi_choice" }>;
  messageId: string;
  isActive: boolean;
}) {
  const { t } = useT();
  const answered = !!block.selected;

  if (answered) {
    return (
      <div className="animate-block-in mx-auto w-full max-w-3xl px-1">
        <div className="rounded-md border border-dashed border-border/70 bg-muted/15 px-3 py-2">
          <p className="terminal-label mb-1 text-muted-foreground">{t("chat.agentQuestion")}</p>
          <p className="font-mono text-xs leading-snug text-muted-foreground">{block.question}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="animate-block-in mx-auto w-full max-w-3xl px-1">
      <div className="rounded-md border-2 border-dashed border-primary/35 bg-accent/5 p-3 sm:p-4">
        <p className="terminal-label mb-2 text-primary">{t("chat.agentQuestion")}</p>
        <MultiChoiceBlock block={block} messageId={messageId} isActive={isActive} />
      </div>
    </div>
  );
}
