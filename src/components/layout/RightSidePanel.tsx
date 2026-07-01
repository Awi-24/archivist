import { useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ProjectPanel } from "@/components/layout/ProjectPanel";
import { PairReviewPanel } from "@/components/layout/PairReviewPanel";
import { ResizableRightPanel } from "@/components/layout/ResizableRightPanel";
import { useT } from "@/i18n";
import { usePairReviewStore } from "@/stores/pairReviewStore";
import { useProjectPanelStore } from "@/stores/projectPanelStore";
import { cn } from "@/lib/utils";

type RightTab = "monitor" | "pair";

export function RightSidePanel({ reviewId, projectDir }: { reviewId: string; projectDir: string }) {
  const { t } = useT();
  const [tab, setTab] = useState<RightTab>("pair");
  const loading = useProjectPanelStore((s) => s.loading);
  const refreshAll = useProjectPanelStore((s) => s.refreshAll);
  const pendingCount = usePairReviewStore((s) => s.pendingCount);
  const setReviewId = usePairReviewStore((s) => s.setReviewId);
  const refreshPendingCount = usePairReviewStore((s) => s.refreshPendingCount);
  const loadPairReview = usePairReviewStore((s) => s.load);

  useEffect(() => {
    setReviewId(reviewId);
    void refreshPendingCount();
    void loadPairReview();
  }, [reviewId, setReviewId, refreshPendingCount, loadPairReview]);

  return (
    <ResizableRightPanel>
      <div className="flex shrink-0 items-center gap-1 border-b border-border px-2 py-1.5 pl-3">
        <div className="flex min-w-0 flex-1 gap-0.5">
          <button
            type="button"
            className={cn(
              "relative flex-1 rounded px-2 py-1 font-mono text-[10px] transition-colors",
              tab === "monitor"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:bg-accent",
            )}
            onClick={() => setTab("monitor")}
          >
            {t("rightPanel.monitor")}
          </button>
          <button
            type="button"
            className={cn(
              "relative flex-1 rounded px-2 py-1 font-mono text-[10px] transition-colors",
              tab === "pair"
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:bg-accent",
            )}
            onClick={() => setTab("pair")}
          >
            <span className="inline-flex items-center justify-center gap-1">
              {t("rightPanel.pairReview")}
              {pendingCount > 0 && (
                <span
                  className={cn(
                    "inline-flex min-w-[1rem] items-center justify-center rounded-full px-1 font-mono text-[8px] leading-none",
                    tab === "pair"
                      ? "bg-primary-foreground text-primary"
                      : "bg-destructive text-destructive-foreground",
                  )}
                  aria-label={t("pairReview.count", { total: pendingCount, pending: pendingCount })}
                >
                  {pendingCount > 99 ? "99+" : pendingCount}
                </span>
              )}
            </span>
          </button>
        </div>
        {tab === "monitor" && (
          <Button
            variant="ghost"
            size="icon"
            className="h-6 w-6 shrink-0"
            onClick={() => void refreshAll()}
            disabled={loading}
            title={t("panel.refresh")}
          >
            <RefreshCw className={cn("h-3 w-3", loading && "animate-spin")} />
          </Button>
        )}
      </div>

      <div className="relative min-h-0 min-w-0 flex-1 overflow-hidden">
        <div className={cn("absolute inset-0 min-w-0", tab !== "monitor" && "pointer-events-none invisible")}>
          <ProjectPanel reviewId={reviewId} projectDir={projectDir} embedded />
        </div>
        <div className={cn("absolute inset-0 min-w-0", tab !== "pair" && "pointer-events-none invisible")}>
          <PairReviewPanel reviewId={reviewId} />
        </div>
      </div>
    </ResizableRightPanel>
  );
}
