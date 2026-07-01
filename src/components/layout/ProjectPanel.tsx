import { useEffect } from "react";
import { File, FileText, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { PrismaFunnel } from "@/components/chat/blocks/PrismaFunnel";
import { useT } from "@/i18n";
import { usePipelineLogStore } from "@/stores/pipelineLogStore";
import { emptyFunnel, useProjectPanelStore } from "@/stores/projectPanelStore";
import { cn } from "@/lib/utils";

export function ProjectPanel({
  reviewId,
  projectDir,
  embedded = false,
}: {
  reviewId: string;
  projectDir: string;
  embedded?: boolean;
}) {
  const { t } = useT();
  const funnel = useProjectPanelStore((s) => s.funnel);
  const papers = useProjectPanelStore((s) => s.papers);
  const files = useProjectPanelStore((s) => s.files);
  const loading = useProjectPanelStore((s) => s.loading);
  const setContext = useProjectPanelStore((s) => s.setContext);
  const refreshAll = useProjectPanelStore((s) => s.refreshAll);
  const openFile = useProjectPanelStore((s) => s.openFile);
  const logLines = usePipelineLogStore((s) => s.lines);

  useEffect(() => {
    setContext(reviewId, projectDir);
    void refreshAll();
  }, [reviewId, projectDir, setContext, refreshAll]);

  const funnelBlock = funnel ?? emptyFunnel();
  const prismaUi = {
    type: "prisma_funnel" as const,
    identified: funnelBlock.identified,
    title_screened: funnelBlock.title_passed,
    abstract_screened: funnelBlock.abstract_passed,
    full_text_reviewed: funnelBlock.pdf_downloaded,
    included: funnelBlock.included,
  };

  const scaffoldFiles = files.filter(
    (f) =>
      f.relative.startsWith("pdfs/") ||
      f.relative.startsWith("results/") ||
      f.relative.startsWith("logs/") ||
      f.relative.startsWith("protocols/") ||
      f.relative.startsWith("db/"),
  );

  return (
    <div className={cn("flex h-full min-h-0 min-w-0 flex-col", !embedded && "w-[var(--project-panel-width)] shrink-0 border-l border-border bg-muted/30")}>
      {!embedded && (
        <div className="flex shrink-0 items-center justify-between border-b border-border px-2 py-2">
          <p className="terminal-label">{t("panel.title")}</p>
          <Button
            variant="ghost"
            size="icon"
            className="h-7 w-7"
            onClick={() => void refreshAll()}
            disabled={loading}
            title={t("panel.refresh")}
          >
            <RefreshCw className={cn("h-3.5 w-3.5", loading && "animate-spin")} />
          </Button>
        </div>
      )}

      <ScrollArea className="min-h-0 min-w-0 flex-1">
        <div className="stack-section min-w-0 p-2">
          <section className="min-w-0">
            <p className="mb-1 font-mono text-xs font-medium text-muted-foreground">
              {t("panel.prisma")}
            </p>
            <PrismaFunnel block={prismaUi} compact />
          </section>

          <section className="min-w-0">
            <p className="mb-1 font-mono text-xs font-medium text-muted-foreground">
              {t("panel.papers")} ({papers.length})
            </p>
            <div className="max-h-48 min-w-0 space-y-1 overflow-y-auto overflow-x-hidden rounded-md border border-border bg-paper p-1">
              {papers.length === 0 ? (
                <p className="p-2 font-mono text-xs text-muted-foreground">{t("panel.noPapers")}</p>
              ) : (
                papers.slice(0, 80).map((p) => (
                  <button
                    key={p.id}
                    type="button"
                    className="flex w-full flex-col rounded px-2 py-1 text-left hover:bg-accent disabled:opacity-50"
                    onClick={() => p.pdf_path && void openFile(p.pdf_path)}
                    disabled={!p.pdf_path}
                  >
                    <span className="line-clamp-2 font-mono text-[10px] leading-tight">{p.title}</span>
                    <span className="font-mono text-[9px] text-muted-foreground">
                      {p.screening_state}
                      {p.doi ? ` · ${p.doi.slice(0, 24)}` : ""}
                    </span>
                  </button>
                ))
              )}
            </div>
          </section>

          <section className="min-w-0">
            <p className="mb-1 font-mono text-xs font-medium text-muted-foreground">
              {t("panel.scaffold")}
            </p>
            <div className="max-h-40 min-w-0 space-y-0.5 overflow-y-auto overflow-x-hidden rounded-md border border-border bg-paper p-1">
              {scaffoldFiles.length === 0 ? (
                <p className="p-2 font-mono text-xs text-muted-foreground">{t("panel.noFiles")}</p>
              ) : (
                scaffoldFiles.map((f) => (
                  <button
                    key={f.path}
                    type="button"
                    className="flex w-full items-center gap-1.5 rounded px-2 py-1 text-left hover:bg-accent"
                    onClick={() => void openFile(f.path)}
                  >
                    {f.kind === "pdf" ? (
                      <FileText className="h-3 w-3 shrink-0" />
                    ) : (
                      <File className="h-3 w-3 shrink-0" />
                    )}
                    <span className="truncate font-mono text-[10px]">{f.relative}</span>
                  </button>
                ))
              )}
            </div>
          </section>

          <section className="min-w-0">
            <p className="mb-1 font-mono text-xs font-medium text-muted-foreground">
              {t("panel.activity")}
            </p>
            <div className="max-h-36 min-w-0 space-y-0.5 overflow-y-auto overflow-x-hidden rounded-md border border-border bg-paper p-1 font-mono text-[9px] leading-snug">
              {logLines.length === 0 ? (
                <p className="p-2 text-muted-foreground">{t("panel.noActivity")}</p>
              ) : (
                logLines
                  .slice()
                  .reverse()
                  .map((l, i) => (
                    <div key={`${l.ts}-${i}`} className="border-b border-border/50 px-1 py-0.5 last:border-0">
                      <span className="text-muted-foreground">[{l.phase}] </span>
                      <span
                        className={cn(
                          "break-all",
                          l.level === "error" && "text-destructive",
                          l.level === "warn" && "text-amber-600",
                        )}
                      >
                        {l.message}
                      </span>
                    </div>
                  ))
              )}
            </div>
          </section>
        </div>
      </ScrollArea>
    </div>
  );
}
