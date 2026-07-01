import { ArrowRight, BookOpen } from "lucide-react";
import { StatusBadge } from "@/components/ui/status-badge";
import { useT } from "@/i18n";
import type { UiBlock } from "@/types/messages";

export function PaperBatch({ block }: { block: Extract<UiBlock, { type: "paper_batch" }> }) {
  const { t } = useT();
  const newCount = block.new_count ?? 0;

  return (
    <div className="animate-block-in mt-2 rounded-md border-2 border-border bg-paper p-3 text-xs">
      <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 font-mono font-medium">
        <BookOpen className="h-3.5 w-3.5" />
        <span>{block.label ?? t("paper.articles")}</span>
        {newCount > 0 && (
          <span className="text-success">
            +{newCount} {t("paper.new")}
          </span>
        )}
        <span className="text-muted-foreground">
          · {block.total} {t("paper.totalInReview")}
        </span>
      </div>
      <ul className="mt-1 space-y-0.5 pl-4">
        {block.papers.slice(0, 8).map((p) => (
          <li key={p.paper_id} className="flex items-center gap-1 text-muted-foreground">
            <ArrowRight className="h-3 w-3 shrink-0" />
            <span className="truncate">{p.title}</span>
            {p.decision && (
              <span className="ml-auto shrink-0">
                <StatusBadge decision={p.decision} />
              </span>
            )}
          </li>
        ))}
        {block.total > 8 && (
          <li className="text-muted-foreground/70">{t("paper.andMore", { n: block.total - 8 })}</li>
        )}
      </ul>
    </div>
  );
}
