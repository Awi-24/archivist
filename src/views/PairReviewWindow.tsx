import { useEffect } from "react";
import { useParams, useSearchParams } from "react-router-dom";
import { PairReviewPanel } from "@/components/layout/PairReviewPanel";
import { usePairReviewStore, type ScreeningPhase } from "@/stores/pairReviewStore";
import { useT } from "@/i18n";

const PHASES: ScreeningPhase[] = ["title", "abstract", "fulltext"];

export function PairReviewWindow() {
  const { t } = useT();
  const { id } = useParams<{ id: string }>();
  const [search] = useSearchParams();
  const setPhase = usePairReviewStore((s) => s.setPhase);

  useEffect(() => {
    const ph = search.get("phase");
    if (ph && PHASES.includes(ph as ScreeningPhase)) {
      setPhase(ph as ScreeningPhase);
    }
  }, [search, setPhase]);

  if (!id) {
    return (
      <div className="flex min-h-screen items-center justify-center font-mono text-sm text-muted-foreground">
        {t("pairReview.noReview")}
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col bg-background">
      <header className="shrink-0 border-b border-border px-4 py-2">
        <h1 className="font-mono text-sm font-medium">{t("pairReview.windowTitle")}</h1>
        <p className="font-mono text-[10px] text-muted-foreground">
          review_id = {id.slice(0, 8)}…
        </p>
      </header>
      <main className="min-h-0 flex-1">
        <PairReviewPanel reviewId={id} standalone />
      </main>
    </div>
  );
}
