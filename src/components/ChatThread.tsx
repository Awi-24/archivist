import { invoke } from "@tauri-apps/api/core";
import {
  CheckCircle,
  FileText,
  Loader2,
  Wrench,
  ArrowRight,
  Users,
  BookOpen,
  BarChart3,
} from "lucide-react";
import { useChatStore } from "@/stores/chatStore";
import { Button } from "@/components/ui/button";
import { MarkdownContent } from "@/components/MarkdownContent";
import type { ContentBlock, UiBlock } from "@/types/messages";

// ── Generative UI blocks ──────────────────────────────────────────────────────

function ReportCard({ block }: { block: Extract<UiBlock, { type: "report" }> }) {
  return (
    <div className="mt-2 rounded-md border border-emerald-200 bg-emerald-50 p-3 dark:border-emerald-900 dark:bg-emerald-950/40">
      <div className="flex items-center gap-2 text-emerald-800 dark:text-emerald-300">
        <FileText className="h-4 w-4 shrink-0" />
        <span className="text-sm font-medium">{block.title}</span>
      </div>
      <p className="mt-1 break-all font-mono text-xs text-emerald-700 dark:text-emerald-400">{block.path}</p>
      {block.preview && (
        <div className="mt-2 max-h-40 overflow-hidden rounded border border-emerald-200/60 bg-white/60 p-2 dark:border-emerald-800 dark:bg-black/20">
          <MarkdownContent content={block.preview} className="text-xs opacity-80" />
        </div>
      )}
    </div>
  );
}

function PrismaFunnel({ block }: { block: Extract<UiBlock, { type: "prisma_funnel" }> }) {
  const stages = [
    { label: "Identificados", n: block.identified },
    { label: "Triagem título", n: block.title_screened },
    { label: "Triagem abstract", n: block.abstract_screened },
    { label: "Texto completo", n: block.full_text_reviewed },
    { label: "Incluídos", n: block.included, highlight: true },
  ];
  const max = block.identified || 1;
  return (
    <div className="mt-2 rounded-md border bg-background p-3">
      <div className="mb-2 flex items-center gap-2 text-sm font-medium">
        <BarChart3 className="h-4 w-4 text-primary" />
        Funil PRISMA
      </div>
      <div className="flex flex-col gap-1.5">
        {stages.map((s, i) => (
          <div key={i} className="flex items-center gap-2">
            <span
              className={`w-36 shrink-0 text-right text-xs ${
                s.highlight ? "font-bold text-emerald-700 dark:text-emerald-400" : "text-muted-foreground"
              }`}
            >
              {s.label}
            </span>
            <div
              className={`h-5 rounded-sm ${s.highlight ? "bg-emerald-500" : "bg-primary/30"}`}
              style={{ width: `${Math.max(8, (s.n / max) * 200)}px` }}
            />
            <span className="text-xs font-medium tabular-nums">{s.n}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function PaperCard({ block }: { block: Extract<UiBlock, { type: "paper_card" }> }) {
  const decisionColor =
    block.decision === "include"
      ? "border-emerald-200 bg-emerald-50 dark:border-emerald-900 dark:bg-emerald-950/30"
      : block.decision === "exclude"
        ? "border-red-200 bg-red-50 dark:border-red-900 dark:bg-red-950/30"
        : "border-yellow-200 bg-yellow-50 dark:border-yellow-900 dark:bg-yellow-950/30";
  return (
    <div className={`mt-1 rounded-md border p-3 text-xs ${decisionColor}`}>
      <p className="text-sm font-medium">{block.title}</p>
      {block.authors.length > 0 && (
        <p className="mt-0.5 flex items-center gap-1 text-muted-foreground">
          <Users className="h-3 w-3" />
          {block.authors.slice(0, 3).join(", ")}
          {block.authors.length > 3 ? " et al." : ""}
          {block.year ? ` (${block.year})` : ""}
        </p>
      )}
      {block.abstract_text && (
        <p className="mt-1 line-clamp-3 text-foreground/70">{block.abstract_text}</p>
      )}
      {block.exclusion_reason && (
        <p className="mt-1 text-destructive">Excluído: {block.exclusion_reason}</p>
      )}
    </div>
  );
}

function PaperBatch({ block }: { block: Extract<UiBlock, { type: "paper_batch" }> }) {
  return (
    <div className="mt-2 rounded-md border bg-background p-3 text-xs">
      <div className="flex items-center gap-2 font-medium">
        <BookOpen className="h-3.5 w-3.5" />
        {block.label ?? "Artigos"} — {block.total} total
      </div>
      <ul className="mt-1 space-y-0.5 pl-4">
        {block.papers.slice(0, 8).map((p) => (
          <li key={p.paper_id} className="flex items-center gap-1 text-muted-foreground">
            <ArrowRight className="h-3 w-3 shrink-0" />
            <span className="truncate">{p.title}</span>
            {p.decision && (
              <span
                className={`ml-auto shrink-0 font-medium ${
                  p.decision === "include" ? "text-emerald-600" : "text-destructive"
                }`}
              >
                {p.decision}
              </span>
            )}
          </li>
        ))}
        {block.total > 8 && (
          <li className="text-muted-foreground/70">… e mais {block.total - 8}</li>
        )}
      </ul>
    </div>
  );
}

function CheckpointCard({ block }: { block: Extract<UiBlock, { type: "checkpoint" }> }) {
  const c = block.paper_counts;
  const included = "included" in c ? c.included : 0;
  const excluded = "excluded" in c ? c.excluded : 0;
  return (
    <div className="mt-2 rounded-md border border-blue-200 bg-blue-50 px-3 py-2 text-xs text-blue-800 dark:border-blue-900 dark:bg-blue-950/40 dark:text-blue-300">
      <span className="font-medium">Checkpoint:</span> {block.label}
      <span className="ml-2 text-blue-600 dark:text-blue-400">
        ✓ {included} incluídos · ✗ {excluded} excluídos
      </span>
    </div>
  );
}

function UiBlockRenderer({ block }: { block: UiBlock }) {
  switch (block.type) {
    case "report":
      return <ReportCard block={block} />;
    case "prisma_funnel":
      return <PrismaFunnel block={block} />;
    case "paper_batch":
      return <PaperBatch block={block} />;
    case "paper_card":
      return <PaperCard block={block} />;
    case "checkpoint":
      return <CheckpointCard block={block} />;
    default:
      return null;
  }
}

// ── Tool call block ───────────────────────────────────────────────────────────

function ToolCallBlock({ block }: { block: Extract<ContentBlock, { type: "tool_call" }> }) {
  const isDone = block.status === "completed";
  const isError = block.status === "error";
  return (
    <div className="my-1 rounded-md border bg-background px-3 py-2 text-xs">
      <div className="flex items-center gap-2">
        {isDone ? (
          <CheckCircle className="h-3.5 w-3.5 shrink-0 text-emerald-600" />
        ) : isError ? (
          <Wrench className="h-3.5 w-3.5 shrink-0 text-destructive" />
        ) : (
          <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin text-muted-foreground" />
        )}
        <Wrench className="h-3 w-3 shrink-0 text-muted-foreground" />
        <span className="font-mono font-medium">{block.tool_name}</span>
      </div>
      {!isDone && block.progress_label && (
        <p className="mt-1 pl-7 text-muted-foreground">{block.progress_label}</p>
      )}
      {isDone && block.summary && !block.ui_block && (
        <p className="mt-1 pl-7 text-foreground/70">{block.summary}</p>
      )}
      {isDone && block.ui_block && (
        <div className="pl-1 pt-1">
          <UiBlockRenderer block={block.ui_block} />
        </div>
      )}
    </div>
  );
}

// ── Multi-choice (ask_user) ───────────────────────────────────────────────────

function MultiChoiceBlock({
  block,
  messageId,
}: {
  block: Extract<ContentBlock, { type: "multi_choice" }>;
  messageId: string;
}) {
  const resolveChoice = useChatStore((s) => s.resolveChoice);

  const handleSelect = async (choice: string) => {
    if (block.selected) return;
    resolveChoice(messageId, block.prompt_id, choice);
    try {
      await invoke("submit_ask_user_response", { promptId: block.prompt_id, answer: choice });
    } catch (e) {
      console.error("submit_ask_user_response failed", e);
    }
  };

  return (
    <div className="my-2 rounded-md border border-primary/20 bg-background p-3 shadow-sm">
      <p className="mb-3 text-sm font-medium">{block.question}</p>
      <div className="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
        {block.choices.map((c) => (
          <Button
            key={c}
            size="sm"
            variant={block.selected === c ? "default" : "outline"}
            disabled={!!block.selected}
            className="h-auto min-h-9 justify-start whitespace-normal text-left"
            onClick={() => handleSelect(c)}
          >
            {c}
          </Button>
        ))}
      </div>
      {block.selected && (
        <p className="mt-2 text-xs text-muted-foreground">
          Resposta: <span className="font-medium text-foreground">{block.selected}</span>
        </p>
      )}
    </div>
  );
}

// ── Block router ──────────────────────────────────────────────────────────────

function BlockRenderer({
  block,
  i,
  messageId,
}: {
  block: ContentBlock;
  i: number;
  messageId: string;
}) {
  if (block.type === "text") {
    return <MarkdownContent key={i} content={block.text} />;
  }
  if (block.type === "tool_call") return <ToolCallBlock key={i} block={block} />;
  if (block.type === "multi_choice") {
    return <MultiChoiceBlock key={i} block={block} messageId={messageId} />;
  }
  if (block.type === "checkpoint") {
    return <CheckpointCard key={i} block={block} />;
  }
  if (block.type === "prisma_funnel") return <PrismaFunnel key={i} block={block} />;
  if (block.type === "paper_card") return <PaperCard key={i} block={block} />;
  if (block.type === "paper_batch") return <PaperBatch key={i} block={block} />;
  if (block.type === "report") return <ReportCard key={i} block={block} />;
  return null;
}

// ── Thread ────────────────────────────────────────────────────────────────────

export function ChatThread() {
  const messages = useChatStore((s) => s.messages);
  const streaming = useChatStore((s) => s.streaming);

  const allMessages = streaming ? [...messages, streaming] : messages;

  return (
    <div className="flex-1 overflow-y-auto p-4">
      {allMessages.length === 0 ? (
        <div className="flex h-full items-center justify-center text-center text-muted-foreground">
          <div className="max-w-sm space-y-2">
            <p className="font-medium text-foreground">Inicie sua revisão sistemática</p>
            <p className="text-sm">
              Descreva o tema que quer investigar. O assistente guiará cada etapa PRISMA com perguntas
              estruturadas e painéis visuais de triagem.
            </p>
          </div>
        </div>
      ) : (
        <div className="mx-auto max-w-3xl space-y-4">
          {allMessages.map((msg) => (
            <div
              key={msg.id}
              className={`rounded-lg p-4 ${
                msg.role === "user" ? "ml-8 bg-primary/5" : "mr-8 bg-muted/50"
              }`}
            >
              <p className="mb-2 text-xs font-medium text-muted-foreground">
                {msg.role === "user" ? "Você" : "Archivist"}
              </p>
              <div className="space-y-2">
                {msg.blocks.map((block, i) => (
                  <BlockRenderer key={i} block={block} i={i} messageId={msg.id} />
                ))}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
