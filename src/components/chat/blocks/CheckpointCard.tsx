import { useT } from "@/i18n";
import type { UiBlock } from "@/types/messages";

export function CheckpointCard({ block }: { block: Extract<UiBlock, { type: "checkpoint" }> }) {
  const { t } = useT();
  const c = block.paper_counts;
  const included = "included" in c ? c.included : 0;
  const excluded = "excluded" in c ? c.excluded : 0;

  return (
    <div className="animate-block-in mt-2 rounded-md border border-dashed border-border bg-muted px-3 py-2 font-mono text-xs">
      <span className="font-medium">{t("checkpoint.label")}</span> {block.label}
      <span className="ml-2 text-muted-foreground">
        {t("checkpoint.counts", { included, excluded })}
      </span>
    </div>
  );
}
