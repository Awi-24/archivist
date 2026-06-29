import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import * as api from "../api";
import type { ScreeningReport, ScreeningProgressEvent } from "../api/types";
import { Button, Card, SectionLabel } from "../components/ui";
import { PrismaFunnel } from "../components/PrismaFunnel";
import { ProgressFeed } from "../components/ProgressFeed";
import { useReviewStore } from "../stores/reviewStore";
import { useProgressStore } from "../stores/progressStore";

interface StageConfig {
  key: "t1" | "t2" | "t3";
  label: string;
  description: string;
  run: (id: string) => Promise<ScreeningReport>;
}

const STAGES: StageConfig[] = [
  { key: "t1", label: "T1 — TITLE", description: "Screens Identified records by title", run: api.runScreenTitles },
  { key: "t2", label: "T2 — ABSTRACT", description: "Screens TitleInclude + TitleUncertain", run: api.runScreenAbstracts },
  { key: "t3", label: "T3 — FULLTEXT RAG", description: "RAG-assisted full-text screening", run: api.runScreenFulltext },
];

export function Screening() {
  const review = useReviewStore(s => s.activeReview);
  const { start, stop, addScreeningEvent } = useProgressStore();
  const [counts, setCounts] = useState<[string, number][]>([]);
  const [running, setRunning] = useState<string | null>(null);
  const [lastReport, setLastReport] = useState<ScreeningReport | null>(null);
  const [error, setError] = useState("");

  async function refreshCounts() {
    if (!review) return;
    try { setCounts(await api.countRecordsByState(review.id)); } catch {}
  }

  useEffect(() => { refreshCounts(); }, [review]);

  async function runStage(stage: StageConfig) {
    if (!review || running) return;
    setError("");
    setRunning(stage.key);
    start(stage.key);

    const unlisten = await listen<ScreeningProgressEvent>("screening-progress", (e) => {
      addScreeningEvent(e.payload);
    });

    try {
      const report = await stage.run(review.id);
      setLastReport(report);
      await refreshCounts();
    } catch (e: any) {
      setError(String(e));
    } finally {
      unlisten();
      stop();
      setRunning(null);
    }
  }

  if (!review) return <div className="p-6 text-muted font-mono text-sm">No review selected.</div>;

  return (
    <div className="p-6 flex flex-col gap-6 overflow-y-auto">
      <div>
        <SectionLabel>PRISMA FLOW</SectionLabel>
        <PrismaFunnel counts={counts} />
      </div>

      <div>
        <SectionLabel>SCREENING STAGES</SectionLabel>
        <div className="flex flex-col gap-3">
          {STAGES.map((stage) => (
            <Card key={stage.key} className="flex items-center justify-between gap-4">
              <div>
                <div className="font-bold text-sm">{stage.label}</div>
                <div className="text-xs text-muted font-mono">{stage.description}</div>
              </div>
              <Button
                onClick={() => runStage(stage)}
                disabled={!!running}
                variant={running === stage.key ? "ghost" : "primary"}
                size="sm"
              >
                {running === stage.key ? "RUNNING…" : "RUN"}
              </Button>
            </Card>
          ))}
        </div>
      </div>

      {error && <p className="text-xs text-danger font-mono border border-danger p-2">{error}</p>}

      {lastReport && (
        <Card>
          <SectionLabel>LAST REPORT</SectionLabel>
          <div className="grid grid-cols-4 gap-2 font-mono text-sm">
            {[["TOTAL", lastReport.total], ["INCLUDE", lastReport.included], ["EXCLUDE", lastReport.excluded], ["UNCERTAIN", lastReport.uncertain]].map(([k, v]) => (
              <div key={k as string} className="border border-ink p-2 text-center">
                <div className="label-upper">{k}</div>
                <div className="text-xl font-bold">{v}</div>
              </div>
            ))}
          </div>
        </Card>
      )}

      <ProgressFeed />
    </div>
  );
}
