import { BarChart3 } from "lucide-react";
import { useT } from "@/i18n";
import { cn } from "@/lib/utils";
import type { UiBlock } from "@/types/messages";

export function PrismaFunnel({
  block,
  compact = false,
}: {
  block: Extract<UiBlock, { type: "prisma_funnel" }>;
  compact?: boolean;
}) {
  const { t } = useT();
  const stages: { label: string; n: number; highlight?: boolean }[] = [
    { label: t("prisma.identified"), n: block.identified },
  ];
  if ((block.after_det_filter ?? 0) > 0) {
    stages.push({ label: t("prisma.afterFilters"), n: block.after_det_filter! });
  }
  stages.push(
    { label: t("prisma.titleScreened"), n: block.title_screened },
    { label: t("prisma.abstractScreened"), n: block.abstract_screened },
    { label: t("prisma.fullTextReviewed"), n: block.full_text_reviewed },
    { label: t("prisma.included"), n: block.included, highlight: true },
  );
  const max = block.identified || 1;

  return (
    <div
      className={cn(
        "animate-block-in mt-2 rounded-md border border-border bg-paper",
        compact ? "min-w-0 overflow-hidden p-2" : "overflow-x-auto p-2 sm:p-3",
      )}
    >
      <div className="mb-2 flex items-center gap-2 font-mono text-xs font-medium sm:text-sm">
        <BarChart3 className="h-4 w-4 shrink-0 text-foreground" />
        {t("prisma.funnel")}
      </div>
      <div className={cn("flex flex-col gap-1.5", !compact && "min-w-[12rem]")}>
        {stages.map((s, i) => {
          const pct = Math.max(8, (s.n / max) * 100);
          return (
            <div key={i} className="flex min-w-0 items-center gap-1.5 sm:gap-2">
              <span
                className={cn(
                  "shrink-0 truncate text-right text-[10px] sm:text-xs",
                  compact ? "w-14" : "w-20 sm:w-28 md:w-36",
                  s.highlight ? "font-bold text-foreground" : "text-muted-foreground",
                )}
              >
                {s.label}
              </span>
              <div className="flex h-5 min-w-0 flex-1 items-center">
                <div
                  className={`h-full rounded-sm transition-all duration-[var(--duration-normal)] ${
                    s.highlight ? "bg-foreground" : "bg-muted-foreground/30"
                  }`}
                  style={{ width: `${pct}%`, minWidth: "0.5rem" }}
                />
              </div>
              <span className="w-8 shrink-0 text-right text-xs font-medium tabular-nums">{s.n}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
