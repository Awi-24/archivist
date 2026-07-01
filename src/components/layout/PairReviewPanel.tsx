import { useEffect, useState } from "react";
import { Check, ExternalLink, Loader2, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Textarea } from "@/components/ui/textarea";
import { Badge } from "@/components/ui/badge";
import { useT } from "@/i18n";
import {
  type PairReviewItem,
  type ScreeningPhase,
  usePairReviewStore,
} from "@/stores/pairReviewStore";
import { useProjectPanelStore } from "@/stores/projectPanelStore";
import { cn } from "@/lib/utils";

const PHASES: ScreeningPhase[] = ["title", "abstract", "fulltext"];

function DecisionBadge({ decision, label }: { decision?: string | null; label: string }) {
  if (!decision) return null;
  const inc = decision === "include";
  return (
    <Badge
      variant="outline"
      className={cn(
        "font-mono text-[9px]",
        inc ? "border-success text-success" : "border-destructive text-destructive",
      )}
    >
      {label}: {decision}
    </Badge>
  );
}

function PaperReviewCard({
  item,
  deciding,
  onDecide,
  onOpenDetail,
}: {
  item: PairReviewItem;
  deciding: boolean;
  onDecide: (decision: "include" | "exclude", rationale?: string) => void;
  onOpenDetail: () => void;
}) {
  const { t } = useT();
  const [excludeReason, setExcludeReason] = useState("");
  const [showExclude, setShowExclude] = useState(false);
  const p = item.paper;

  return (
    <article className="rounded-md border border-border bg-paper p-2">
      <button
        type="button"
        className="mb-1 w-full text-left"
        onClick={onOpenDetail}
      >
        <p className="line-clamp-2 font-mono text-[11px] font-medium leading-snug hover:underline">
          {p.title}
        </p>
        <p className="mt-0.5 font-mono text-[9px] text-muted-foreground">
          {p.year ?? "—"}
          {p.doi ? ` · ${p.doi.slice(0, 28)}` : ""}
          {" · "}
          {p.screening_state}
        </p>
      </button>

      <div className="mb-1.5 flex flex-wrap gap-1">
        <DecisionBadge decision={item.ai_decision} label={t("pairReview.ai")} />
        <DecisionBadge decision={item.human_decision} label={t("pairReview.human")} />
      </div>

      {item.ai_rationale && (
        <p className="mb-1.5 line-clamp-2 font-mono text-[9px] text-muted-foreground">
          {item.ai_rationale}
        </p>
      )}

      {showExclude && (
        <Textarea
          className="mb-1.5 min-h-[48px] font-mono text-[10px]"
          placeholder={t("pairReview.excludeReason")}
          value={excludeReason}
          onChange={(e) => setExcludeReason(e.target.value)}
        />
      )}

      <div className="flex gap-1">
        <Button
          size="sm"
          variant="outline"
          className="h-7 flex-1 gap-1 font-mono text-[10px] text-success hover:bg-success/10"
          disabled={deciding}
          onClick={() => onDecide("include")}
        >
          {deciding ? <Loader2 className="h-3 w-3 animate-spin" /> : <Check className="h-3 w-3" />}
          {t("pairReview.include")}
        </Button>
        <Button
          size="sm"
          variant="outline"
          className="h-7 flex-1 gap-1 font-mono text-[10px] text-destructive hover:bg-destructive/10"
          disabled={deciding}
          onClick={() => {
            if (!showExclude) {
              setShowExclude(true);
              return;
            }
            onDecide("exclude", excludeReason || undefined);
            setShowExclude(false);
            setExcludeReason("");
          }}
        >
          {deciding ? <Loader2 className="h-3 w-3 animate-spin" /> : <X className="h-3 w-3" />}
          {showExclude ? t("pairReview.confirmExclude") : t("pairReview.exclude")}
        </Button>
      </div>
    </article>
  );
}

function PaperDetailOverlay({
  item,
  onClose,
  onDecide,
  deciding,
}: {
  item: PairReviewItem;
  onClose: () => void;
  onDecide: (decision: "include" | "exclude", rationale?: string) => void;
  deciding: boolean;
}) {
  const { t } = useT();
  const [excludeReason, setExcludeReason] = useState("");
  const p = item.paper;

  return (
    <div className="absolute inset-0 z-20 flex flex-col bg-background/95 backdrop-blur-sm">
      <div className="flex shrink-0 items-center justify-between border-b border-border px-2 py-1.5">
        <p className="font-mono text-xs font-medium">{t("pairReview.detail")}</p>
        <Button variant="ghost" size="sm" className="h-7 font-mono text-[10px]" onClick={onClose}>
          {t("common.back")}
        </Button>
      </div>
      <ScrollArea className="min-h-0 flex-1 p-2">
        <h3 className="mb-2 font-mono text-sm font-medium leading-snug">{p.title}</h3>
        <p className="mb-2 font-mono text-[10px] text-muted-foreground">{p.authors}</p>
        {p.abstract_text && (
          <section className="mb-3">
            <p className="mb-1 font-mono text-[10px] font-medium text-muted-foreground">
              {t("pairReview.abstract")}
            </p>
            <p className="whitespace-pre-wrap font-mono text-[10px] leading-relaxed">{p.abstract_text}</p>
          </section>
        )}
        {item.ai_rationale && (
          <section className="mb-3 rounded-md border border-border bg-muted/40 p-2">
            <p className="mb-1 font-mono text-[10px] font-medium">{t("pairReview.aiRationale")}</p>
            <p className="font-mono text-[10px]">{item.ai_rationale}</p>
            {item.ai_model && (
              <p className="mt-1 font-mono text-[9px] text-muted-foreground">model: {item.ai_model}</p>
            )}
          </section>
        )}
        {item.human_rationale && (
          <section className="mb-3 rounded-md border border-border bg-muted/40 p-2">
            <p className="mb-1 font-mono text-[10px] font-medium">{t("pairReview.humanRationale")}</p>
            <p className="font-mono text-[10px]">{item.human_rationale}</p>
          </section>
        )}
        <Textarea
          className="mb-2 min-h-[56px] font-mono text-[10px]"
          placeholder={t("pairReview.excludeReason")}
          value={excludeReason}
          onChange={(e) => setExcludeReason(e.target.value)}
        />
        <div className="flex gap-2">
          <Button
            className="flex-1 gap-1 font-mono text-xs"
            variant="outline"
            disabled={deciding}
            onClick={() => onDecide("include")}
          >
            <Check className="h-3.5 w-3.5" />
            {t("pairReview.include")}
          </Button>
          <Button
            className="flex-1 gap-1 font-mono text-xs"
            variant="outline"
            disabled={deciding}
            onClick={() => onDecide("exclude", excludeReason || undefined)}
          >
            <X className="h-3.5 w-3.5" />
            {t("pairReview.exclude")}
          </Button>
        </div>
      </ScrollArea>
    </div>
  );
}

export function PairReviewPanel({
  reviewId,
  standalone = false,
}: {
  reviewId: string;
  standalone?: boolean;
}) {
  const { t } = useT();
  const phase = usePairReviewStore((s) => s.phase);
  const items = usePairReviewStore((s) => s.items);
  const loading = usePairReviewStore((s) => s.loading);
  const decidingId = usePairReviewStore((s) => s.decidingId);
  const setReviewId = usePairReviewStore((s) => s.setReviewId);
  const setPhase = usePairReviewStore((s) => s.setPhase);
  const load = usePairReviewStore((s) => s.load);
  const decide = usePairReviewStore((s) => s.decide);
  const openWindow = usePairReviewStore((s) => s.openWindow);
  const openFile = useProjectPanelStore((s) => s.openFile);
  const [detailItem, setDetailItem] = useState<PairReviewItem | null>(null);

  useEffect(() => {
    setReviewId(reviewId);
    void load();
  }, [reviewId, setReviewId, load]);

  const pending = items.filter((i) => !i.human_decision).length;

  return (
    <div className="relative flex h-full min-h-0 flex-col">
      <div className="shrink-0 border-b border-border px-2 py-1.5">
        <div className="mb-1 flex items-center justify-between gap-1">
          <p className="font-mono text-[10px] text-muted-foreground">
            {t("pairReview.subtitle")}
          </p>
          {!standalone && (
            <Button
              variant="ghost"
              size="sm"
              className="h-6 gap-1 px-1.5 font-mono text-[9px]"
              onClick={() => void openWindow()}
              title={t("pairReview.openWindow")}
            >
              <ExternalLink className="h-3 w-3" />
              {t("pairReview.openWindow")}
            </Button>
          )}
        </div>
        <div className="flex gap-0.5">
          {PHASES.map((ph) => (
            <button
              key={ph}
              type="button"
              className={cn(
                "flex-1 rounded px-1 py-1 font-mono text-[9px] transition-colors",
                phase === ph
                  ? "bg-primary text-primary-foreground"
                  : "bg-muted text-muted-foreground hover:bg-accent",
              )}
              onClick={() => setPhase(ph)}
            >
              {t(`pairReview.phase.${ph}`)}
            </button>
          ))}
        </div>
        <p className="mt-1 font-mono text-[9px] text-muted-foreground">
          {loading
            ? t("pairReview.loading")
            : t("pairReview.count", { total: items.length, pending })}
        </p>
      </div>

      <ScrollArea className="min-h-0 flex-1">
        <div className="space-y-2 p-2">
          {items.length === 0 && !loading ? (
            <p className="p-4 text-center font-mono text-xs text-muted-foreground">
              {t("pairReview.empty")}
            </p>
          ) : (
            items.map((item) => (
              <PaperReviewCard
                key={item.paper.id}
                item={item}
                deciding={decidingId === item.paper.id}
                onDecide={(d, r) => void decide(item.paper.id, d, r)}
                onOpenDetail={() => setDetailItem(item)}
              />
            ))
          )}
        </div>
      </ScrollArea>

      {detailItem && (
        <PaperDetailOverlay
          item={detailItem}
          deciding={decidingId === detailItem.paper.id}
          onClose={() => setDetailItem(null)}
          onDecide={async (d, r) => {
            await decide(detailItem.paper.id, d, r);
            if (detailItem.paper.pdf_path && d === "include") {
              void openFile(detailItem.paper.pdf_path);
            }
            setDetailItem(null);
          }}
        />
      )}
    </div>
  );
}
