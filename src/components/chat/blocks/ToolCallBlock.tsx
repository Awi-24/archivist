import { CheckCircle, Loader2, Wrench } from "lucide-react";
import type { ContentBlock } from "@/types/messages";
import { UiBlockRenderer } from "../BlockRenderer";

export function ToolCallBlock({ block }: { block: Extract<ContentBlock, { type: "tool_call" }> }) {
  const isDone = block.status === "completed";
  const isError = block.status === "error";

  return (
    <div className="animate-block-in my-1 rounded-md border-2 border-border bg-paper px-3 py-2 font-mono text-xs">
      <div className="flex items-center gap-2">
        {isDone ? (
          <CheckCircle className="h-3.5 w-3.5 shrink-0 text-success" />
        ) : isError ? (
          <Wrench className="h-3.5 w-3.5 shrink-0 text-destructive" />
        ) : (
          <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin text-muted-foreground" />
        )}
        <span className="text-muted-foreground">&gt;</span>
        <span className="font-medium">{block.tool_name}</span>
        <span className="text-muted-foreground">[{block.status}]</span>
      </div>
      {!isDone && block.progress_label && (
        <p className="mt-1 pl-6 text-muted-foreground">{block.progress_label}</p>
      )}
      {isDone && block.summary && (isError || !block.ui_block) && (
        <p className={`mt-1 pl-6 ${isError ? "text-destructive" : "text-foreground/70"}`}>
          {block.summary}
        </p>
      )}
      {isDone && block.ui_block && (
        <div className="pt-1">
          <UiBlockRenderer block={block.ui_block} />
        </div>
      )}
    </div>
  );
}
