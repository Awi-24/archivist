import { FileText } from "lucide-react";
import { MarkdownContent } from "@/components/MarkdownContent";
import type { UiBlock } from "@/types/messages";

export function ReportCard({ block }: { block: Extract<UiBlock, { type: "report" }> }) {
  return (
    <div className="animate-block-in mt-2 rounded-md border-2 border-border bg-paper p-3">
      <div className="flex items-center gap-2 text-success">
        <FileText className="h-4 w-4 shrink-0" />
        <span className="font-mono text-sm font-medium">{block.title}</span>
      </div>
      <p className="mt-1 break-all font-mono text-xs text-muted-foreground">{block.path}</p>
      {block.preview && (
        <div className="mt-2 max-h-40 overflow-hidden rounded-md border-2 border-border bg-background/50 p-2">
          <MarkdownContent content={block.preview} className="text-xs opacity-90" />
        </div>
      )}
    </div>
  );
}
