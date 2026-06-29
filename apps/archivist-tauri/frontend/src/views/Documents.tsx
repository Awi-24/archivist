import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { convertFileSrc } from "@tauri-apps/api/core";
import * as api from "../api";
import type { IndexProgressEvent, PdfEntry } from "../api/types";
import { Badge, Button, SectionLabel } from "../components/ui";
import { ProgressFeed } from "../components/ProgressFeed";
import { useReviewStore } from "../stores/reviewStore";
import { useProgressStore } from "../stores/progressStore";

export function Documents() {
  const review = useReviewStore(s => s.activeReview);
  const { start, stop, addIndexEvent } = useProgressStore();
  const [pdfs, setPdfs] = useState<PdfEntry[]>([]);
  const [selected, setSelected] = useState<PdfEntry | null>(null);
  const [indexing, setIndexing] = useState(false);
  const [error, setError] = useState("");

  async function load() {
    if (!review) return;
    try { setPdfs(await api.getDownloadedPdfs(review.id)); } catch {}
  }

  useEffect(() => { load(); }, [review]);

  async function handleIndex() {
    if (!review || indexing) return;
    setIndexing(true);
    start("index");
    const unlisten = await listen<IndexProgressEvent>("index-progress", e => addIndexEvent(e.payload));
    try {
      await api.runIndexPdfs(review.id);
      await load();
    } catch (e: any) { setError(String(e)); }
    finally { unlisten(); stop(); setIndexing(false); }
  }

  if (!review) return <div className="p-6 text-muted font-mono text-sm">No review selected.</div>;

  return (
    <div className="p-4 flex flex-col gap-4 h-full overflow-hidden">
      <div className="flex items-center justify-between">
        <SectionLabel>DOCUMENTS</SectionLabel>
        <Button size="sm" onClick={handleIndex} disabled={indexing}>
          {indexing ? "INDEXING…" : "INDEX PDFs"}
        </Button>
      </div>

      {error && <p className="text-xs text-danger font-mono border border-danger p-2">{error}</p>}

      <div className="flex gap-4 flex-1 min-h-0">
        {/* File list */}
        <div className="w-72 border border-ink overflow-y-auto bg-surface shrink-0">
          {pdfs.length === 0 && (
            <div className="p-4 text-xs text-muted font-mono">No PDFs downloaded yet.</div>
          )}
          {pdfs.map(pdf => (
            <button
              key={pdf.record_id}
              onClick={() => setSelected(pdf)}
              className={`w-full text-left border-b border-ink/20 p-2 hover:bg-bg transition-colors ${selected?.record_id === pdf.record_id ? "bg-ink text-bg" : ""}`}
            >
              <div className="text-xs font-bold leading-snug line-clamp-2">{pdf.record_title}</div>
              <div className="mt-1">
                <Badge label={pdf.status.toUpperCase()} color={pdf.status === "downloaded" ? "green" : "red"} />
              </div>
            </button>
          ))}
        </div>

        {/* PDF viewer */}
        <div className="flex-1 border border-ink overflow-hidden bg-surface">
          {selected ? (
            <iframe
              src={convertFileSrc(selected.local_path)}
              className="w-full h-full border-0"
              title={selected.record_title}
            />
          ) : (
            <div className="flex items-center justify-center h-full text-muted font-mono text-sm">
              Select a document to view
            </div>
          )}
        </div>
      </div>

      <ProgressFeed />
    </div>
  );
}
