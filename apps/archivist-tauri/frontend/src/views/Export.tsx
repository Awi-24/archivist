import { useState } from "react";
import * as api from "../api";
import { Button, SectionLabel } from "../components/ui";
import { useReviewStore } from "../stores/reviewStore";

type Format = "ris" | "bib" | "csv" | "audit" | "prisma" | "mermaid";

const FORMATS: { key: Format; label: string; filename: string }[] = [
  { key: "ris",     label: "RIS",        filename: "references.ris" },
  { key: "bib",     label: "BibTeX",     filename: "references.bib" },
  { key: "csv",     label: "CSV",        filename: "records.csv" },
  { key: "audit",   label: "AUDIT LOG",  filename: "audit.csv" },
  { key: "prisma",  label: "PRISMA",     filename: "prisma.txt" },
  { key: "mermaid", label: "MERMAID",    filename: "prisma.mmd" },
];

export function Export() {
  const review = useReviewStore(s => s.activeReview);
  const [preview, setPreview] = useState("");
  const [previewLabel, setPreviewLabel] = useState("");
  const [allRecords, setAllRecords] = useState(false);
  const [loading, setLoading] = useState<Format | null>(null);
  const [error, setError] = useState("");

  if (!review) return <div className="p-6 text-muted font-mono text-sm">No review selected.</div>;

  async function generate(fmt: Format) {
    setLoading(fmt);
    setError("");
    try {
      let content = "";
      switch (fmt) {
        case "ris":     content = await api.exportRis(review!.id, allRecords); break;
        case "bib":     content = await api.exportBib(review!.id, allRecords); break;
        case "csv":     content = await api.exportCsv(review!.id, allRecords); break;
        case "audit":   content = await api.exportAudit(review!.id); break;
        case "prisma":  content = await api.getPrismaFlow(review!.id); break;
        case "mermaid": content = await api.getPrismaMermaid(review!.id); break;
      }
      setPreview(content);
      setPreviewLabel(fmt.toUpperCase());
    } catch (e: any) { setError(String(e)); }
    finally { setLoading(null); }
  }

  async function save(fmt: Format) {
    await generate(fmt);
    if (!preview) return;
    const f = FORMATS.find(x => x.key === fmt)!;
    await api.saveExportFile(preview, f.filename);
  }

  return (
    <div className="p-4 flex gap-4 h-full overflow-hidden">
      {/* Controls */}
      <div className="w-64 flex flex-col gap-4 shrink-0">
        <SectionLabel>EXPORT</SectionLabel>
        <label className="flex items-center gap-2 text-xs font-mono cursor-pointer">
          <input type="checkbox" checked={allRecords} onChange={e => setAllRecords(e.target.checked)} />
          Include all (not just Included)
        </label>
        <div className="flex flex-col gap-2">
          {FORMATS.map(f => (
            <div key={f.key} className="flex gap-1">
              <Button size="sm" variant="outline" className="flex-1" onClick={() => generate(f.key)} disabled={!!loading}>
                {loading === f.key ? "…" : f.label}
              </Button>
              <Button size="sm" onClick={() => save(f.key)} disabled={!!loading} title="Save to file">
                ↓
              </Button>
            </div>
          ))}
        </div>
        {error && <p className="text-xs text-danger font-mono">{error}</p>}
      </div>

      {/* Preview */}
      <div className="flex-1 border border-ink bg-surface flex flex-col overflow-hidden">
        {previewLabel && <div className="label-upper border-b border-ink px-3 py-2">{previewLabel} PREVIEW</div>}
        <pre className="flex-1 overflow-auto p-3 text-xs font-mono text-ink whitespace-pre-wrap">
          {preview || "Select a format to preview"}
        </pre>
        {preview && (
          <div className="border-t border-ink p-2 flex justify-end">
            <Button size="sm" variant="outline" onClick={() => navigator.clipboard.writeText(preview)}>
              COPY
            </Button>
          </div>
        )}
      </div>
    </div>
  );
}
