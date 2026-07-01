import { Users } from "lucide-react";
import { useT } from "@/i18n";
import type { UiBlock } from "@/types/messages";
import { cn } from "@/lib/utils";

export function PaperCard({ block }: { block: Extract<UiBlock, { type: "paper_card" }> }) {
  const { t } = useT();
  const decisionStyle =
    block.decision === "include"
      ? "border-success bg-success/10"
      : block.decision === "exclude"
        ? "border-destructive bg-destructive/10"
        : "border-warning bg-warning/10";

  return (
    <div className={cn("animate-block-in mt-1 rounded-md border p-2 text-xs sm:p-3", decisionStyle)}>
      <p className="break-words font-serif text-sm font-medium">{block.title}</p>
      {block.authors.length > 0 && (
        <p className="mt-0.5 flex items-center gap-1 text-muted-foreground">
          <Users className="h-3 w-3" />
          {block.authors.slice(0, 3).join(", ")}
          {block.authors.length > 3 ? " et al." : ""}
          {block.year ? ` (${block.year})` : ""}
        </p>
      )}
      {block.abstract_text && (
        <p className="mt-1 line-clamp-3 text-foreground/80">{block.abstract_text}</p>
      )}
      {block.exclusion_reason && (
        <p className="mt-1 text-destructive">
          {t("paper.excluded")} {block.exclusion_reason}
        </p>
      )}
    </div>
  );
}
