import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import * as api from "../api";
import type { ChatMsg, MsgBlock, ToolCallBlock, WizardBlock } from "../api/types";
import { Badge, Button, ProgressBar, Spinner } from "../components/ui";
import { useReviewStore } from "../stores/reviewStore";

// ── Wizard types ──────────────────────────────────────────────────────────────

interface WizardDraft {
  title: string;
  research_question: string;
  inclusion: string[];
  exclusion: string[];
}

interface WizardState {
  phase: "collecting" | "refining";
  rawDescription: string;
  draft: WizardDraft | null;
}

// ── LLM prompts ───────────────────────────────────────────────────────────────

const DRAFT_SYSTEM = `You are helping a researcher create a systematic review protocol. Based on the description provided, generate a concise, academically appropriate protocol draft.

Reply in EXACTLY this format — no extra text, no explanations, no markdown:
TITLE: <concise academic title>
RQ: <research question in PCC or PICO format, one sentence>
INCLUDE: <inclusion criterion 1>
INCLUDE: <inclusion criterion 2>
INCLUDE: <inclusion criterion 3>
EXCLUDE: <exclusion criterion 1>
EXCLUDE: <exclusion criterion 2>`;

function refineSystem(draft: WizardDraft): string {
  return `You are helping refine a systematic review protocol.
Current draft:
TITLE: ${draft.title}
RQ: ${draft.research_question}
${draft.inclusion.map(c => `INCLUDE: ${c}`).join("\n")}
${draft.exclusion.map(c => `EXCLUDE: ${c}`).join("\n")}

Apply the researcher's requested changes and reply with the COMPLETE updated protocol using the SAME format. Do not add any extra text:
TITLE: ...
RQ: ...
INCLUDE: ...
EXCLUDE: ...`;
}

function parseDraft(text: string): WizardDraft | null {
  const lines = text.split("\n").map(l => l.trim()).filter(Boolean);
  const title     = lines.find(l => l.toUpperCase().startsWith("TITLE:"))?.replace(/^TITLE:\s*/i, "").trim() ?? "";
  const rq        = lines.find(l => l.toUpperCase().startsWith("RQ:"))?.replace(/^RQ:\s*/i, "").trim() ?? "";
  const inclusion = lines.filter(l => l.toUpperCase().startsWith("INCLUDE:")).map(l => l.replace(/^INCLUDE:\s*/i, "").trim());
  const exclusion = lines.filter(l => l.toUpperCase().startsWith("EXCLUDE:")).map(l => l.replace(/^EXCLUDE:\s*/i, "").trim());
  if (!title || !rq) return null;
  return { title, research_question: rq, inclusion, exclusion };
}

function draftToText(draft: WizardDraft): string {
  const incList = draft.inclusion.length ? draft.inclusion.map(c => `  • ${c}`).join("\n") : "  (none)";
  const excList = draft.exclusion.length  ? draft.exclusion.map(c => `  • ${c}`).join("\n") : "  (none)";
  return [
    "📋 Review Protocol Draft\n",
    `Title: ${draft.title}\n`,
    `Research Question: ${draft.research_question}\n`,
    `Inclusion criteria:\n${incList}`,
    `\nExclusion criteria:\n${excList}`,
    `\n\nReply "sim" to create the review, or tell me what to change.`,
  ].join("\n");
}

const CONFIRM_WORDS = ["yes", "sim", "ok", "criar", "create", "confirmar", "confirm", "cria"];
function isConfirm(text: string) {
  const lower = text.toLowerCase().trim();
  return CONFIRM_WORDS.some(w => lower === w || lower === w + ".");
}

// ── Block renderers ───────────────────────────────────────────────────────────

function TextBubble({ content, isUser }: { content: string; isUser: boolean }) {
  return (
    <div
      className={`max-w-[80%] px-3 py-2 text-sm leading-relaxed whitespace-pre-wrap border border-ink ${isUser ? "bg-ink text-bg ml-auto" : "bg-surface text-ink"}`}
      style={{ boxShadow: isUser ? "3px 3px 0 #3D6B4F" : "3px 3px 0 #1A1A1A" }}
    >
      {content}
    </div>
  );
}

function ToolCallCard({ block }: { block: ToolCallBlock }) {
  const statusColor = block.status === "ok" ? "#3D6B4F" : block.status === "error" ? "#B34040" : "#6B6B6B";
  const statusLabel = block.status === "ok" ? "DONE" : block.status === "error" ? "ERROR" : "RUNNING";

  return (
    <div className="border border-ink bg-surface slide-in" style={{ boxShadow: `3px 3px 0 ${statusColor}`, maxWidth: "420px" }}>
      <div className="flex items-center gap-2 px-3 py-2 border-b border-ink/20">
        {block.status === "running" && <Spinner size={13} />}
        {block.status === "ok"      && <span className="text-accent text-xs font-bold">✓</span>}
        {block.status === "error"   && <span className="text-danger text-xs font-bold">✗</span>}
        <span className="font-bold text-xs uppercase tracking-wider">{block.display}</span>
        <span className="ml-auto">
          <Badge label={statusLabel} color={block.status === "ok" ? "green" : block.status === "error" ? "red" : "gray"} />
        </span>
      </div>
      <div className="px-3 py-2 text-xs font-mono text-muted">{block.argsLabel}</div>
      {block.status === "running" && (
        <div className="px-3 pb-2"><ProgressBar value={0} max={1} /></div>
      )}
      {block.result && typeof block.result === "string" && (
        <div className="px-3 pb-2 text-xs font-mono text-ink border-t border-ink/10 pt-2">{block.result}</div>
      )}
      {block.result && typeof block.result === "object" && block.result.kind === "stats" && (
        <StatsCard counts={(block.result as { kind: "stats"; counts: Record<string, number> }).counts} />
      )}
    </div>
  );
}

function StatsCard({ counts }: { counts: Record<string, number> }) {
  const total = counts["Identified"] ?? 0;
  const t1    = (counts["TitleInclude"] ?? 0) + (counts["TitleUncertain"] ?? 0);
  const t2    = (counts["AbstractInclude"] ?? 0) + (counts["AbstractUncertain"] ?? 0);
  const t3    = counts["FulltextFetched"] ?? 0;
  const final = counts["Included"] ?? 0;

  return (
    <div className="px-3 pb-3 border-t border-ink/10 pt-2">
      <div className="grid grid-cols-5 gap-1">
        {[
          { label: "Identified", val: total },
          { label: "After T1",   val: t1 },
          { label: "After T2",   val: t2 },
          { label: "Fetched",    val: t3 },
          { label: "Included",   val: final },
        ].map(({ label, val }) => (
          <div key={label} className="flex flex-col items-center border border-ink/30 py-2 px-1 bg-bg text-center">
            <span className="font-bold text-base font-mono">{val}</span>
            <span className="label-upper text-[9px]">{label}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function ActionButtons({ items, onAction }: { items: { label: string; id: string }[]; onAction: (id: string) => void }) {
  return (
    <div className="flex flex-wrap gap-2 mt-1">
      {items.map(({ label, id }) => (
        <Button key={id} variant="outline" size="sm" onClick={() => onAction(id)}>
          {label}
        </Button>
      ))}
    </div>
  );
}

function WizardPrompt({ block, onAnswer }: { block: WizardBlock; onAnswer: (val: string) => void }) {
  const [val, setVal] = useState("");
  return (
    <div className="border border-ink bg-surface slide-in" style={{ boxShadow: "3px 3px 0 #3D6B4F", maxWidth: "520px" }}>
      {block.step !== undefined && block.total !== undefined && (
        <div className="px-3 py-2 border-b border-ink/20 flex items-center gap-2">
          <span className="text-xs font-mono text-muted">Step {block.step + 1} of {block.total}</span>
          <ProgressBar value={block.step + 1} max={block.total} />
        </div>
      )}
      <div className="px-3 py-3">
        <p className="text-sm font-bold mb-2">{block.question}</p>
        {block.hint && <p className="text-xs text-muted font-mono mb-3">{block.hint}</p>}
        <div className="flex gap-2">
          <textarea
            autoFocus
            rows={3}
            className="flex-1 border border-ink px-2.5 py-1.5 text-sm font-mono focus:outline-none focus:ring-1 focus:ring-accent resize-none"
            value={val}
            onChange={e => setVal(e.target.value)}
            onKeyDown={e => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); if (val.trim()) { onAnswer(val); setVal(""); } } }}
            placeholder={block.hint ?? "Shift+Enter for new line, Enter to send"}
          />
          <Button size="sm" className="self-end" onClick={() => { if (val.trim()) { onAnswer(val); setVal(""); } }}>OK</Button>
        </div>
      </div>
    </div>
  );
}

function BlockRenderer({
  block,
  isUser,
  onAction,
  onWizardAnswer,
}: {
  block: MsgBlock;
  isUser: boolean;
  onAction: (id: string) => void;
  onWizardAnswer: (val: string) => void;
}) {
  switch (block.kind) {
    case "text":     return <TextBubble content={block.content} isUser={isUser} />;
    case "tool_call": return <ToolCallCard block={block} />;
    case "stats":    return <div className="border border-ink bg-surface neo-card"><StatsCard counts={block.counts} /></div>;
    case "actions":  return <ActionButtons items={block.items} onAction={onAction} />;
    case "wizard":   return <WizardPrompt block={block} onAnswer={onWizardAnswer} />;
    default:         return null;
  }
}

// ── Quick suggestions ─────────────────────────────────────────────────────────

const QUICK = [
  { label: "Criar protocolo de revisão", id: "wizard" },
  { label: "Mostrar status da triagem",  id: "stats" },
  { label: "Sugerir queries de busca",   id: "suggest_queries" },
  { label: "Explicar as etapas PRISMA",  id: "explain_prisma" },
];

// ── Main component ────────────────────────────────────────────────────────────

let msgCounter = 0;
function uid() { return String(++msgCounter); }

export function Chat() {
  const navigate = useNavigate();
  const review   = useReviewStore(s => s.activeReview);
  const [msgs, setMsgs]   = useState<ChatMsg[]>([]);
  const [input, setInput] = useState("");
  const [loading, setLoading] = useState(false);
  const [wizard, setWizard]   = useState<WizardState | null>(null);
  const bottomRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [msgs]);

  function pushMsg(msg: ChatMsg) { setMsgs(m => [...m, msg]); }

  function updateLastBlock(updater: (block: ToolCallBlock) => ToolCallBlock) {
    setMsgs(m => {
      const copy = [...m];
      const last = { ...copy[copy.length - 1] };
      last.blocks = last.blocks.map(b => b.kind === "tool_call" ? updater(b as ToolCallBlock) : b);
      copy[copy.length - 1] = last;
      return copy;
    });
  }

  // ── Wizard logic ──────────────────────────────────────────────────────────────

  function startWizard() {
    setWizard({ phase: "collecting", rawDescription: "", draft: null });
    pushMsg({
      id: uid(), role: "assistant", blocks: [
        {
          kind: "text",
          content: "Vamos criar seu protocolo de revisão. Me conte sobre a revisão que você quer fazer — tema, escopo, o que você quer descobrir. Pode ser informal, sem se preocupar com formato.",
        },
        {
          kind: "wizard",
          step: 0, total: 2,
          question: "Descreva sua revisão:",
          field: "topic",
          hint: "ex: quero revisar tecnologias de memória de longa duração em agentes de IA publicadas nos últimos 5 anos",
        },
      ],
    });
  }

  async function handleWizardAnswer(val: string) {
    if (!wizard) return;
    const trimmed = val.trim();
    if (!trimmed) return;

    // ── Phase: collecting initial description ─────────────────────────────────
    if (wizard.phase === "collecting") {
      pushMsg({ id: uid(), role: "user", blocks: [{ kind: "text", content: trimmed }] });
      setWizard({ ...wizard, rawDescription: trimmed });
      setLoading(true);
      try {
        const reply = await api.chatCompletion("", [{ role: "user", content: trimmed }], DRAFT_SYSTEM);
        const draft = parseDraft(reply);
        if (!draft) throw new Error("O modelo não seguiu o formato esperado. Tente descrever sua revisão de outra forma.");
        setWizard({ phase: "refining", rawDescription: trimmed, draft });
        pushMsg({
          id: uid(), role: "assistant", blocks: [
            { kind: "text", content: draftToText(draft) },
          ],
        });
      } catch (e: unknown) {
        const err = String(e);
        const isConn = err.includes("request failed") || err.includes("Cannot reach") || err.includes("connection");
        pushMsg({
          id: uid(), role: "assistant", blocks: [
            { kind: "text", content: isConn ? "⚠ Não foi possível conectar ao LLM. Verifique se o LM Studio ou Ollama está rodando e a URL está correta em Settings." : `Erro: ${err}` },
            ...(isConn ? [{ kind: "actions" as const, items: [{ label: "Abrir Settings", id: "go_settings" }] }] : []),
          ],
        });
        setWizard(null);
      } finally {
        setLoading(false);
      }
      return;
    }

    // ── Phase: refining draft ─────────────────────────────────────────────────
    pushMsg({ id: uid(), role: "user", blocks: [{ kind: "text", content: trimmed }] });

    if (isConfirm(trimmed)) {
      if (!wizard.draft) return;
      setLoading(true);
      const draft = wizard.draft;
      setWizard(null);
      try {
        const created = await api.createReview(draft.title, draft.research_question, draft.inclusion, draft.exclusion);
        const reviews = await api.listReviews();
        useReviewStore.getState().setReviews(reviews);
        useReviewStore.getState().setActiveReview(created);
        pushMsg({
          id: uid(), role: "assistant", blocks: [
            { kind: "text", content: `✓ Revisão criada: ${created.title}\n\nAgora você pode rodar uma busca na aba Search.` },
            { kind: "actions", items: [{ label: "Ir para Search", id: "go_search" }] },
          ],
        });
      } catch (e: unknown) {
        pushMsg({ id: uid(), role: "assistant", blocks: [{ kind: "text", content: `Erro ao criar revisão: ${String(e)}` }] });
      } finally {
        setLoading(false);
      }
      return;
    }

    // Refinement request — send change to LLM
    if (!wizard.draft) return;
    setLoading(true);
    try {
      const reply = await api.chatCompletion("", [{ role: "user", content: trimmed }], refineSystem(wizard.draft));
      const newDraft = parseDraft(reply);
      if (!newDraft) throw new Error("O modelo não seguiu o formato esperado. Tente descrever a alteração de outra forma.");
      setWizard({ ...wizard, draft: newDraft });
      pushMsg({
        id: uid(), role: "assistant", blocks: [
          { kind: "text", content: draftToText(newDraft) },
        ],
      });
    } catch (e: unknown) {
      pushMsg({ id: uid(), role: "assistant", blocks: [{ kind: "text", content: `Erro ao refinar protocolo: ${String(e)}` }] });
    } finally {
      setLoading(false);
    }
  }

  // ── LLM chat ──────────────────────────────────────────────────────────────────

  async function sendToLlm(text: string) {
    setLoading(true);
    const history = msgs
      .filter(m => m.role !== "system")
      .flatMap(m => m.blocks
        .filter(b => b.kind === "text")
        .map(b => ({ role: m.role as "user" | "assistant", content: (b as { kind: "text"; content: string }).content }))
      );
    try {
      const reply = await api.chatCompletion(review?.id ?? "", [...history, { role: "user", content: text }]);
      const blocks: MsgBlock[] = [{ kind: "text", content: reply }];
      if (review) {
        const lower = reply.toLowerCase();
        const actions: { label: string; id: string }[] = [];
        if (lower.includes("t1") || lower.includes("title screen"))  actions.push({ label: "Run T1", id: "run_t1" });
        if (lower.includes("t2") || lower.includes("abstract"))      actions.push({ label: "Run T2", id: "run_t2" });
        if (lower.includes("t3") || lower.includes("fulltext"))      actions.push({ label: "Run T3", id: "run_t3" });
        if (lower.includes("pdf") || lower.includes("download"))     actions.push({ label: "Fetch PDFs", id: "fetch_pdfs" });
        if (lower.includes("stat") || lower.includes("progress"))    actions.push({ label: "Show Stats", id: "stats" });
        if (actions.length > 0) blocks.push({ kind: "actions", items: actions });
      }
      pushMsg({ id: uid(), role: "assistant", blocks });
    } catch (e: unknown) {
      const err = String(e);
      const isConn = err.includes("request failed") || err.includes("Cannot reach") || err.includes("connection");
      pushMsg({
        id: uid(), role: "assistant", blocks: [
          { kind: "text", content: isConn ? "⚠ Não foi possível conectar ao LLM. Verifique se o LM Studio ou Ollama está rodando e a URL está correta." : `Error: ${err}` },
          ...(isConn ? [{ kind: "actions" as const, items: [{ label: "Open Settings", id: "go_settings" }] }] : []),
        ],
      });
    } finally {
      setLoading(false);
    }
  }

  async function send(text?: string) {
    const content = text ?? input.trim();
    if (!content || loading) return;
    setInput("");
    if (wizard?.phase === "refining") {
      await handleWizardAnswer(content);
      return;
    }
    pushMsg({ id: uid(), role: "user", blocks: [{ kind: "text", content }] });
    await sendToLlm(content);
  }

  // ── Actions ───────────────────────────────────────────────────────────────────

  async function runTool(name: string, display: string, argsLabel: string, fn: () => Promise<string | { kind: "stats"; counts: Record<string, number> } | undefined>) {
    if (!review) return;
    const toolBlock: ToolCallBlock = { kind: "tool_call", id: uid(), name, display, argsLabel, status: "running" };
    pushMsg({ id: uid(), role: "assistant", blocks: [toolBlock] });
    try {
      const result = await fn();
      updateLastBlock(b => ({ ...b, status: "ok", result: result ?? undefined }));
    } catch (e: unknown) {
      updateLastBlock(b => ({ ...b, status: "error", result: String(e) }));
    }
  }

  async function handleAction(id: string) {
    if (id === "wizard")      { startWizard(); return; }
    if (id === "go_settings") { navigate("/settings"); return; }
    if (id === "go_search")   { navigate("/search"); return; }

    if (!review) {
      pushMsg({ id: uid(), role: "system", blocks: [{ kind: "text", content: "Nenhuma revisão selecionada. Crie uma com 'Criar protocolo' ou selecione uma na barra lateral." }] });
      return;
    }
    switch (id) {
      case "stats":
        await runTool("get_stats", "Fetch Screening Status", review.title, async () => {
          const counts = await api.countRecordsByState(review.id);
          return { kind: "stats" as const, counts: Object.fromEntries(counts.map(([k, v]) => [k, v])) };
        });
        break;
      case "run_t1":
        await runTool("run_screen_titles", "Run T1 Title Screening", review.title, async () => {
          const r = await api.runScreenTitles(review.id);
          return `Done — ${r.included} included, ${r.excluded} excluded, ${r.uncertain} uncertain of ${r.total}.`;
        });
        break;
      case "run_t2":
        await runTool("run_screen_abstracts", "Run T2 Abstract Screening", review.title, async () => {
          const r = await api.runScreenAbstracts(review.id);
          return `Done — ${r.included} included, ${r.excluded} excluded, ${r.uncertain} uncertain of ${r.total}.`;
        });
        break;
      case "run_t3":
        await runTool("run_screen_fulltext", "Run T3 Fulltext Screening", review.title, async () => {
          const r = await api.runScreenFulltext(review.id);
          return `Done — ${r.included} included, ${r.excluded} excluded, ${r.uncertain} uncertain of ${r.total}.`;
        });
        break;
      case "fetch_pdfs":
        await runTool("run_fetch_pdfs", "Fetch PDFs via Unpaywall", review.title, async () => {
          const r = await api.runFetchPdfs(review.id);
          return `Downloaded ${r.downloaded}/${r.total}. Closed access: ${r.closed_access}. Failed: ${r.failed}.`;
        });
        break;
      case "suggest_queries":
        await sendToLlm("Sugira 5 queries de busca que posso usar para a minha revisão sistemática. Formate-as como strings prontas para usar no OpenAlex.");
        break;
      case "explain_prisma":
        await sendToLlm("Explique as etapas de triagem PRISMA (T1, T2, T3) e o que acontece em cada etapa.");
        break;
    }
  }

  // ── Render ────────────────────────────────────────────────────────────────────

  const showInput = wizard?.phase !== "collecting";

  return (
    <div className="flex flex-col h-full">
      {/* Messages */}
      <div className="flex-1 overflow-y-auto p-4 flex flex-col gap-4">
        {msgs.length === 0 && (
          <div className="flex flex-col gap-3">
            <p className="text-xs font-mono text-muted">
              {review ? `Context: [${review.title}]` : "Nenhuma revisão selecionada — respostas serão genéricas."}
            </p>
            <div className="grid grid-cols-2 gap-2">
              {QUICK.map(({ label, id }) => (
                <button
                  key={id}
                  onClick={() => handleAction(id)}
                  className="neo-btn text-left text-xs px-3 py-2.5 bg-surface font-bold tracking-wide hover:bg-ink hover:text-bg"
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        )}

        {msgs.map((msg) => (
          <div key={msg.id} className={`flex flex-col gap-2 ${msg.role === "user" ? "items-end" : "items-start"}`}>
            {msg.role !== "user" && msg.role !== "system" && (
              <span className="text-[10px] font-mono text-muted uppercase tracking-widest">ARCHIVIST</span>
            )}
            {msg.blocks.map((block, i) => (
              <BlockRenderer
                key={i}
                block={block}
                isUser={msg.role === "user"}
                onAction={handleAction}
                onWizardAnswer={handleWizardAnswer}
              />
            ))}
          </div>
        ))}

        {loading && (
          <div className="flex items-center gap-2">
            <Spinner size={13} />
            <span className="text-xs font-mono text-muted">thinking<span className="blink">…</span></span>
          </div>
        )}
        <div ref={bottomRef} />
      </div>

      {/* Input bar — hidden only when waiting for wizard inline input */}
      {showInput && (
        <div className="border-t border-ink p-3 flex gap-2 bg-bg">
          <textarea
            className="flex-1 border border-ink bg-surface px-2.5 py-1.5 text-sm font-mono text-ink placeholder:text-muted focus:outline-none focus:ring-1 focus:ring-accent resize-none"
            rows={2}
            value={input}
            onChange={e => setInput(e.target.value)}
            placeholder={
              wizard?.phase === "refining"
                ? "Diga 'sim' para criar, ou descreva o que quer alterar…"
                : "Pergunte qualquer coisa sobre sua revisão…  Shift+Enter para nova linha"
            }
            onKeyDown={e => {
              if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); }
            }}
          />
          <Button onClick={() => send()} disabled={loading || !input.trim()} className="self-end">
            SEND
          </Button>
        </div>
      )}
    </div>
  );
}
