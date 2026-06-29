import { useEffect, useState } from "react";
import * as api from "../api";
import type { SearchReport } from "../api/types";
import { Button, Card, Input, SectionLabel, Select } from "../components/ui";
import { useReviewStore } from "../stores/reviewStore";
import { useSettingsStore } from "../stores/settingsStore";

export function Search() {
  const review = useReviewStore(s => s.activeReview);
  const settings = useSettingsStore(s => s.settings);
  const [form, setForm] = useState({ source: "openalex", query: "", limit: "20" });
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<SearchReport | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    if (settings) setForm(f => ({ ...f, query: f.query }));
  }, [settings]);

  async function handleSearch() {
    if (!review || !form.query) return;
    setRunning(true);
    setError("");
    try {
      const r = await api.runSearch(review.id, form.source, form.query, parseInt(form.limit), settings?.unpaywall_email);
      setReport(r);
    } catch (e: any) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  }

  if (!review) return <div className="p-6 text-muted font-mono text-sm">No review selected.</div>;

  return (
    <div className="p-6 flex flex-col gap-6 max-w-2xl">
      <SectionLabel>SEARCH</SectionLabel>
      <Card>
        <div className="flex flex-col gap-3">
          <Select
            label="Source"
            value={form.source}
            onChange={e => setForm(f => ({...f, source: e.target.value}))}
            options={[
              { value: "openalex", label: "OpenAlex" },
              { value: "semanticscholar", label: "Semantic Scholar" },
            ]}
          />
          <div className="flex gap-2 items-end">
            <Input
              label="Query"
              className="flex-1"
              value={form.query}
              onChange={e => setForm(f => ({...f, query: e.target.value}))}
              placeholder='e.g. "retinopathy deep learning"'
              onKeyDown={e => e.key === "Enter" && handleSearch()}
            />
            <Input
              label="Limit"
              className="w-20"
              type="number"
              value={form.limit}
              onChange={e => setForm(f => ({...f, limit: e.target.value}))}
              min="1"
              max="500"
            />
          </div>
          {error && <p className="text-xs text-danger font-mono">{error}</p>}
          <Button onClick={handleSearch} disabled={running || !form.query}>
            {running ? "SEARCHING…" : "RUN SEARCH"}
          </Button>
        </div>
      </Card>

      {report && (
        <Card>
          <SectionLabel>RESULT</SectionLabel>
          <div className="grid grid-cols-3 gap-2 font-mono">
            {[["FETCHED", report.fetched], ["SAVED", report.saved], ["SKIPPED", report.skipped]].map(([k, v]) => (
              <div key={k as string} className="border border-ink p-2 text-center">
                <div className="label-upper">{k}</div>
                <div className="text-2xl font-bold">{v}</div>
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  );
}
