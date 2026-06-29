import { useEffect, useState } from "react";
import * as api from "../api";
import type { Record } from "../api/types";
import { Badge, Button, Card, SectionLabel, Textarea } from "../components/ui";
import { useReviewStore } from "../stores/reviewStore";

const PENDING_STATES = ["Identified", "TitleInclude", "TitleUncertain", "AbstractInclude", "AbstractUncertain", "FulltextFetched"];

export function ManualScreen() {
  const review = useReviewStore(s => s.activeReview);
  const [records, setRecords] = useState<Record[]>([]);
  const [idx, setIdx] = useState(0);
  const [rationale, setRationale] = useState("");
  const [done, setDone] = useState(false);
  const [saving, setSaving] = useState(false);

  async function loadRecords() {
    if (!review) return;
    const all = await Promise.all(
      PENDING_STATES.map(s => api.getRecordsByState(review.id, s))
    );
    setRecords(all.flat());
    setIdx(0);
    setDone(false);
  }

  useEffect(() => { loadRecords(); }, [review]);

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.target instanceof HTMLTextAreaElement) return;
      if (e.key === "i") decide("include");
      if (e.key === "e") decide("exclude");
      if (e.key === "u") decide("uncertain");
      if (e.key === "ArrowRight") next();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const record = records[idx];

  async function decide(decision: string) {
    if (!record || saving) return;
    setSaving(true);
    try {
      await api.saveManualDecision(record.id, decision, rationale);
      setRationale("");
      next();
    } catch (e) { console.error(e); }
    setSaving(false);
  }

  function next() {
    if (idx + 1 >= records.length) { setDone(true); return; }
    setIdx(i => i + 1);
    setRationale("");
  }

  if (!review) return <div className="p-6 text-muted font-mono text-sm">No review selected.</div>;
  if (done || records.length === 0) return (
    <div className="p-6 flex flex-col gap-4">
      <SectionLabel>MANUAL REVIEW</SectionLabel>
      <div className="text-sm font-mono text-muted">No pending records. All caught up.</div>
      <Button variant="outline" size="sm" onClick={loadRecords}>REFRESH</Button>
    </div>
  );

  return (
    <div className="p-4 flex flex-col gap-4 h-full overflow-y-auto">
      <div className="flex items-center justify-between">
        <SectionLabel>MANUAL REVIEW</SectionLabel>
        <span className="text-xs font-mono text-muted">{idx + 1} / {records.length}</span>
      </div>

      <div className="flex gap-4 flex-1 min-h-0">
        {/* Left: Record */}
        <div className="flex-[3] border border-ink p-4 overflow-y-auto flex flex-col gap-3 bg-surface">
          <div className="font-bold text-base leading-snug">{record.title}</div>
          <div className="text-xs font-mono text-muted">
            {record.authors.slice(0, 3).join(", ")}{record.authors.length > 3 ? " et al." : ""} · {record.year ?? "n/a"}
            {record.doi && <> · <a href={`https://doi.org/${record.doi}`} target="_blank" rel="noreferrer" className="text-accent underline">{record.doi}</a></>}
          </div>
          <div className="label-upper">ABSTRACT</div>
          <p className="text-sm text-ink leading-relaxed">{record.abstract_text ?? "No abstract available."}</p>
          <div className="mt-auto flex items-center gap-2 text-xs text-muted font-mono">
            <Badge label={record.screening_state} color="gray" />
            <span>{record.source}</span>
          </div>
        </div>

        {/* Right: Decision */}
        <div className="flex-[2] flex flex-col gap-3">
          <Card>
            <SectionLabel>DECIDE</SectionLabel>
            <div className="flex flex-col gap-2">
              <Button onClick={() => decide("include")} disabled={saving} className="w-full justify-center">
                INCLUDE <span className="text-bg/60 text-xs ml-1">[I]</span>
              </Button>
              <Button onClick={() => decide("exclude")} disabled={saving} variant="danger" className="w-full justify-center">
                EXCLUDE <span className="text-bg/60 text-xs ml-1">[E]</span>
              </Button>
              <Button onClick={() => decide("uncertain")} disabled={saving} variant="outline" className="w-full justify-center">
                UNCERTAIN <span className="text-muted text-xs ml-1">[U]</span>
              </Button>
              <Button onClick={next} variant="ghost" size="sm" className="w-full justify-center">
                SKIP → <span className="text-muted text-xs ml-1">[→]</span>
              </Button>
            </div>
          </Card>
          <Textarea
            label="Rationale (optional)"
            rows={5}
            value={rationale}
            onChange={e => setRationale(e.target.value)}
            placeholder="Reason for decision…"
          />
        </div>
      </div>
    </div>
  );
}
