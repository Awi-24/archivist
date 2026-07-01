import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { useChatStore } from "@/stores/chatStore";
import { isFreeTextIntentChoice } from "@/lib/askUser";
import { useT } from "@/i18n";
import type { ContentBlock } from "@/types/messages";

export function MultiChoiceBlock({
  block,
  messageId,
  isActive,
}: {
  block: Extract<ContentBlock, { type: "multi_choice" }>;
  messageId: string;
  isActive: boolean;
}) {
  const { t } = useT();
  const resolveChoice = useChatStore((s) => s.resolveChoice);
  const [customText, setCustomText] = useState("");
  const [freeTextMode, setFreeTextMode] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const answered = !!block.selected;
  const interactive = isActive && !answered && !submitting;

  const submitAnswer = async (answer: string) => {
    const trimmed = answer.trim();
    if (!trimmed || answered || submitting) return;
    setSubmitting(true);
    try {
      const ok = await invoke<boolean>("submit_ask_user_response", {
        promptId: block.prompt_id,
        answer: trimmed,
      });
      if (ok) {
        resolveChoice(messageId, block.prompt_id, trimmed);
      } else {
        console.error("submit_ask_user_response: no pending prompt for", block.prompt_id);
      }
    } catch (e) {
      console.error("submit_ask_user_response failed", e);
    } finally {
      setSubmitting(false);
    }
  };

  const handleSelect = (choice: string) => {
    if (!interactive) return;
    if (isFreeTextIntentChoice(choice)) {
      setFreeTextMode(true);
      requestAnimationFrame(() => textareaRef.current?.focus());
      return;
    }
    void submitAnswer(choice);
  };

  const handleCustomSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    void submitAnswer(customText);
  };

  return (
    <div className={!isActive && !answered ? "opacity-60" : ""}>
      <p className="mb-3 font-mono text-sm font-medium leading-snug">{block.question}</p>
      <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
        {block.choices.map((c) => (
          <Button
            key={c}
            size="sm"
            variant={block.selected === c ? "success" : "outline"}
            disabled={!interactive}
            className="h-auto min-h-9 justify-start whitespace-normal text-left"
            onClick={() => handleSelect(c)}
          >
            {c}
          </Button>
        ))}
      </div>

      {interactive && (
        <form onSubmit={handleCustomSubmit} className="mt-3 border-t border-border/60 pt-3">
          <p className="mb-1.5 font-mono text-xs text-muted-foreground">
            {freeTextMode ? t("chat.typeYourAnswer") : t("chat.orTypeAnswer")}
          </p>
          <div className="flex flex-col gap-2 sm:flex-row">
            <Textarea
              ref={textareaRef}
              value={customText}
              onChange={(e) => setCustomText(e.target.value)}
              placeholder={t("chat.customAnswerPlaceholder")}
              className="min-h-[var(--spacing-control)] flex-1 resize-none border-border bg-paper text-sm"
              rows={2}
              disabled={!interactive}
            />
            <Button
              type="submit"
              size="sm"
              variant="outline"
              disabled={!customText.trim() || !interactive}
              className="shrink-0 self-end"
            >
              {t("chat.submitAnswer")}
            </Button>
          </div>
        </form>
      )}
    </div>
  );
}
