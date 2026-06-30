# Archivist — Plano de Implementação

## Contexto

O Archivist é uma aplicação desktop multiplataforma para automação de revisões sistemáticas PRISMA, centrada em um agente de IA conversacional. O usuário interage exclusivamente via chat; o agente orquestra as fases de busca, triagem e extração usando tool calls. Os resultados aparecem como componentes React ricos diretamente no chat (Generative UI). O codebase anterior foi descartado — a implementação começa do zero com a arquitetura redefinida abaixo.

**Decisões de usuário confirmadas:**
- Reconstrução do zero (sem reaproveitamento do scaffold antigo)
- Web search: API primária (Serper/Tavily) + scraping como fallback
- Generative UI: componentes React embutidos no chat (estilo Vercel AI SDK)
- Providers LLM: Ollama, LM Studio, OpenAI API, Anthropic API

---

## Layout do Projeto

```
archivist/
├── src/                        # React + TypeScript frontend
│   ├── App.tsx
│   ├── views/
│   │   ├── Hero.tsx            # Seleção de pasta + sessões recentes
│   │   ├── ChatLayout.tsx      # Shell: Sidebar + área de chat
│   │   └── Settings.tsx        # Config de providers LLM + chaves API
│   ├── components/
│   │   ├── Sidebar.tsx         # Lista de sessões de revisão
│   │   ├── ChatThread.tsx      # Renderiza lista de mensagens
│   │   ├── ChatInput.tsx       # Campo de entrada
│   │   └── ui/
│   │       ├── ContentBlockRenderer.tsx   # Dispatcher principal de blocos
│   │       ├── ToolCallCard.tsx           # Status de tool em execução
│   │       ├── MultiChoiceForm.tsx        # Formulários gerativos (ask_user)
│   │       ├── PrismaFunnelCard.tsx       # Funnel PRISMA em tempo real
│   │       ├── PaperCard.tsx             # Card de artigo individual
│   │       ├── PaperBatchCard.tsx        # Resultado de triagem em lote
│   │       └── CheckpointCard.tsx        # Checkpoint com botão restore
│   ├── stores/
│   │   ├── chatStore.ts        # Zustand: mensagens + streaming + _applyEvent
│   │   ├── sessionStore.ts     # Zustand: lista de sessões/revisões
│   │   └── settingsStore.ts    # Zustand: configurações de providers
│   └── types/
│       ├── messages.ts         # ContentBlock union, Message, StreamingMessage
│       └── events.ts           # AgentEvent union (mirror do Rust)
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs              # setup Tauri, registra comandos
│   │   ├── state.rs            # AppState + AskUserRegistry (oneshot registry)
│   │   ├── agent/
│   │   │   ├── mod.rs          # Loop do agente (agentic loop)
│   │   │   ├── events.rs       # AgentEvent, UiBlock, ContentBlock (Rust)
│   │   │   ├── tools.rs        # Trait Tool + registry de tools
│   │   │   └── tools/          # Implementações de cada tool
│   │   │       ├── search.rs
│   │   │       ├── filter.rs
│   │   │       ├── screen_titles.rs
│   │   │       ├── screen_abstracts.rs
│   │   │       ├── fetch_pdfs.rs
│   │   │       ├── screen_fulltext.rs
│   │   │       ├── read_pdf.rs
│   │   │       ├── web_search.rs
│   │   │       ├── checkpoint.rs
│   │   │       ├── generate_report.rs
│   │   │       └── ask_user.rs
│   │   ├── commands/
│   │   │   ├── agent.rs        # run_turn, submit_ask_user_response, restore_checkpoint
│   │   │   ├── sessions.rs     # list/create/delete sessions
│   │   │   ├── papers.rs       # list papers, get stats
│   │   │   ├── settings.rs     # get/set settings
│   │   │   └── messages.rs     # get_messages
│   │   ├── llm/
│   │   │   ├── mod.rs          # Trait LlmProvider (stream, tool_calls)
│   │   │   ├── ollama.rs
│   │   │   ├── openai.rs       # Cobre OpenAI + LM Studio (OpenAI-compat)
│   │   │   └── anthropic.rs
│   │   ├── sources/
│   │   │   ├── mod.rs          # Trait Source
│   │   │   ├── openalex.rs     # OpenAlex API (primário)
│   │   │   ├── pubmed.rs
│   │   │   ├── semantic_scholar.rs
│   │   │   └── crossref.rs
│   │   ├── web_search/
│   │   │   ├── mod.rs
│   │   │   ├── serper.rs       # Serper.dev API
│   │   │   ├── tavily.rs       # Tavily API
│   │   │   └── scraper.rs      # Fallback HTTP scraping
│   │   ├── pipeline/
│   │   │   ├── mod.rs
│   │   │   ├── deterministic.rs  # Filtro por ano, citações, keywords
│   │   │   ├── title.rs          # T2 — triagem por título (LLM)
│   │   │   ├── abstract_.rs      # T3 — triagem por abstract (LLM)
│   │   │   └── fulltext.rs       # T4 — triagem por texto completo (RAG)
│   │   ├── rag/
│   │   │   ├── mod.rs
│   │   │   ├── pdf.rs            # Parsing + chunking de PDFs
│   │   │   ├── embed.rs          # Embedding provider (Ollama/OpenAI)
│   │   │   └── retrieval.rs      # Cosine similarity top-k
│   │   └── storage/
│   │       ├── mod.rs            # SqlitePool wrapper
│   │       └── queries.rs        # Funções de acesso ao banco
│   ├── migrations/
│   │   ├── 001_initial.sql       # reviews, messages, papers, checkpoints, settings
│   │   └── 002_embeddings.sql    # embeddings + chunks para RAG
│   └── Cargo.toml
├── package.json
├── vite.config.ts
├── tailwind.config.ts
└── tsconfig.json
```

---

## Schema SQLite

```sql
-- 001_initial.sql

CREATE TABLE reviews (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    project_dir  TEXT NOT NULL,
    research_q   TEXT,
    protocol     TEXT,         -- JSON: {inclusion_criteria, exclusion_criteria, ...}
    phase        TEXT NOT NULL DEFAULT 'setup',
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Histórico de chat: cada mensagem é um array de ContentBlock (JSON)
CREATE TABLE messages (
    id          TEXT PRIMARY KEY,
    review_id   TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    role        TEXT NOT NULL CHECK(role IN ('user','assistant')),
    turn_index  INTEGER NOT NULL,
    blocks      TEXT NOT NULL DEFAULT '[]',   -- JSON: ContentBlock[]
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(review_id, turn_index)
);
CREATE INDEX idx_messages_review ON messages(review_id, turn_index);

-- Estado dos artigos — state machine
CREATE TABLE papers (
    id              TEXT PRIMARY KEY,
    review_id       TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    source          TEXT NOT NULL,
    source_id       TEXT NOT NULL,
    title           TEXT NOT NULL,
    authors         TEXT NOT NULL DEFAULT '[]',   -- JSON: string[]
    year            INTEGER,
    abstract        TEXT,
    doi             TEXT,
    citations       INTEGER,
    oa_url          TEXT,
    pdf_path        TEXT,
    -- State: identified | det_passed | title_passed | abstract_passed
    --        | pdf_downloaded | fulltext_passed | included | excluded
    screening_state TEXT NOT NULL DEFAULT 'identified',
    exclusion_phase TEXT,
    exclusion_reason TEXT,
    model_used      TEXT,
    created_at      TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(review_id, source, source_id)
);
CREATE INDEX idx_papers_review_state ON papers(review_id, screening_state);

-- Audit log de cada decisão de triagem
CREATE TABLE screening_events (
    id         TEXT PRIMARY KEY,
    paper_id   TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    phase      TEXT NOT NULL,   -- deterministic|title|abstract|fulltext|manual
    decision   TEXT NOT NULL,   -- include|exclude|uncertain
    model      TEXT,
    rationale  TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Checkpoints por fase
CREATE TABLE checkpoints (
    id             TEXT PRIMARY KEY,
    review_id      TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    message_id     TEXT REFERENCES messages(id),
    label          TEXT NOT NULL,
    paper_counts   TEXT NOT NULL,    -- JSON: PaperCounts
    state_snapshot TEXT NOT NULL,    -- JSON: {history: LlmMessage[], phase: string}
    created_at     TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_checkpoints_review ON checkpoints(review_id, created_at);

-- Configurações key-value
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL   -- JSON
);

-- 002_embeddings.sql
CREATE TABLE pdf_chunks (
    id        TEXT PRIMARY KEY,
    paper_id  TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    chunk_idx INTEGER NOT NULL,
    text      TEXT NOT NULL,
    embedding BLOB           -- stored as f32 LE bytes
);
CREATE INDEX idx_chunks_paper ON pdf_chunks(paper_id);
```

---

## Tipos TypeScript Principais

```typescript
// src/types/messages.ts

export type ContentBlock =
  | { type: "text"; text: string }
  | { type: "tool_call"; tool_call_id: string; tool_name: string;
      input: unknown; status: "running"|"completed"|"error";
      progress_label?: string; summary?: string; ui_block?: UiBlock }
  | { type: "multi_choice"; prompt_id: string; question: string;
      choices: string[]; selected?: string }
  | { type: "prisma_funnel"; identified: number; title_screened: number;
      abstract_screened: number; full_text_reviewed: number; included: number }
  | { type: "paper_card"; paper_id: string; title: string; authors: string[];
      year?: number; abstract_text: string;
      decision?: "include"|"exclude"|"maybe"; exclusion_reason?: string }
  | { type: "paper_batch"; papers: PaperSummary[]; total: number }
  | { type: "checkpoint"; checkpoint_id: string; label: string;
      paper_counts: PaperCounts; created_at: string };

export type UiBlock =
  | Extract<ContentBlock, { type: "prisma_funnel"|"paper_card"|"paper_batch" }>;

export type Message = {
  id: string; review_id: string; role: "user"|"assistant";
  turn_index: number; blocks: ContentBlock[]; created_at: string;
};

// Em memória apenas — nunca persistido diretamente
export type StreamingMessage = Omit<Message, "created_at"> & {
  is_streaming: true; turn_id: string;
};
```

---

## Streaming: Tauri Channel + Zustand

O backend usa `tauri::ipc::Channel<AgentEvent>` (não `emit_all`) — escopo por invocação, zero colisões de nome. O frontend abre o canal com `new Channel<AgentEvent>()`, passa para `invoke("run_turn", { ..., channel })`, e processa cada evento no `_applyEvent` do chatStore.

**ask_user** usa `tokio::sync::oneshot`: a tool suspende o loop com `.await` num receiver; o comando `submit_ask_user_response` resolve o sender. Timeout de 10 min.

```
Frontend                        Backend (Tauri command)
──────                          ────────────────────────
invoke("run_turn", channel)──►  [loop]
                                  ├─ LLM stream → TextDelta events
                                  ├─ ToolCallStarted event
                                  ├─ execute_tool()
                                  │   ├─ ToolProgress events
                                  │   └─ (ask_user → AskUser event → await oneshot)
                                  ├─ ToolCallCompleted event
                                  └─ feed result → next LLM call
channel.onmessage ◄─────────────  TurnCompleted (com blocks[] definitivos)
store._applyEvent(event)          ↑ persiste no DB ANTES de emitir isso
```

Quando `TurnCompleted` chega, o store descarta o estado de streaming e substitui pelos `blocks[]` autoritativos do backend — source of truth único.

---

## Pipeline PRISMA — 7 Fases

| Fase | Nome | Tool | State → |
|------|------|------|---------|
| 0 | **Busca** | `search_papers` | `identified` |
| 1 | **Filtro determinístico** | `filter_deterministic` | `det_passed` / `excluded` |
| 2 | **Triagem por título** | `screen_titles` | `title_passed` / `excluded` |
| 3 | **Triagem por abstract** | `screen_abstracts` | `abstract_passed` / `excluded` |
| 4 | **Download PDFs** | `fetch_pdfs` | `pdf_downloaded` |
| 5 | **Triagem fulltext** | `screen_fulltext` | `fulltext_passed` / `excluded` |
| 6 | **Relatório** | `generate_report` | (output .md) |

Checkpoint automático ao término de cada fase. O agente também chama `ask_user` para confirmações (ex: "Encontrei 847 artigos, deseja prosseguir com a triagem por título?").

---

## Tools do Agente

| Tool | Descrição |
|------|-----------|
| `search_papers` | Busca em OpenAlex, PubMed, Semantic Scholar, Crossref; gera queries otimizadas via LLM |
| `web_search` | Serper/Tavily API com fallback scraping |
| `filter_deterministic` | Filtra por ano, nº citações, keywords no título |
| `screen_titles` | Triagem LLM em lote (batched); emite ToolProgress por batch |
| `screen_abstracts` | Triagem LLM de abstract em lote |
| `fetch_pdfs` | Download OA via Unpaywall + oa_locations do OpenAlex |
| `screen_fulltext` | RAG: chunking → embed → retrieval → LLM |
| `read_pdf` | Lê texto completo de um artigo específico (para uso ad-hoc) |
| `save_checkpoint` | Persiste snapshot do estado do agente |
| `get_stats` | Retorna PaperCounts por fase |
| `generate_report` | Gera .md com PRISMA diagram + resumos por artigo |
| `ask_user` | Envia MultiChoiceForm para o usuário; suspende loop até resposta |

---

## Providers LLM

```rust
// Trait unificado — cobre todos os providers
pub trait LlmProvider: Send + Sync {
    async fn stream_with_tools(
        &self,
        messages: &[LlmMessage],
        tools: &[ToolDef],
        system: Option<&str>,
    ) -> anyhow::Result<impl Stream<Item = anyhow::Result<LlmEvent>>>;
}

pub enum LlmProviderKind {
    Ollama,        // localhost:11434
    OpenAiCompat,  // LMStudio (localhost:1234) ou OpenAI
    Anthropic,
}
```

Cada fase pode configurar um modelo diferente:
- Triagem T2 (título): modelo leve (ex: gemma3:4b via Ollama)
- Triagem T3 (abstract): modelo médio (ex: gemma3:12b)
- Triagem T4 (fulltext) + agente principal: modelo mais capaz

---

## Fases de Implementação

### Fase 0 — Scaffold
- Commitar as deleções staged (`git commit -m "chore: clear old scaffold"`) para limpar o working tree
- Inicializar projeto Tauri 2 com `create-tauri-app` (React + TypeScript + Vite)
- Tailwind CSS + shadcn/ui base
- Routing: Hero → ChatLayout → Settings
- SQLite com sqlx + migrations

### Fase 1 — Storage
- Arquivo `storage/mod.rs` + `storage/queries.rs`
- CRUD completo: reviews, messages, papers, checkpoints, settings
- `AppState` + `AskUserRegistry` em `state.rs`

### Fase 2 — LLM Providers
- Trait `LlmProvider` com streaming
- `ollama.rs`, `openai.rs` (LMStudio incluso), `anthropic.rs`
- Tauri commands em `commands/settings.rs` para configurar providers

### Fase 3 — Agent Loop + Tools Base
- `agent/mod.rs`: loop principal com acumulação de stream e execução de tools
- `agent/events.rs`: `AgentEvent` enum completo
- Tools: `ask_user`, `save_checkpoint`, `get_stats`, `generate_report`
- Tauri commands: `run_turn`, `submit_ask_user_response`, `restore_checkpoint`

### Fase 4 — Sources + Web Search
- `sources/openalex.rs` (primário) + PubMed, Semantic Scholar, Crossref
- `web_search/serper.rs`, `web_search/tavily.rs`, `web_search/scraper.rs`
- Tool `search_papers` + geração de queries via LLM

### Fase 5 — Pipeline de Triagem
- `pipeline/deterministic.rs`: filtro por ano, citações, keywords
- `pipeline/title.rs` + `pipeline/abstract_.rs`: triagem LLM batched com progress events
- Tools `filter_deterministic`, `screen_titles`, `screen_abstracts`

### Fase 6 — PDF + RAG
- `rag/pdf.rs`: extração de texto com `pdf-extract`
- `rag/embed.rs`: embeddings (Ollama ou OpenAI-compat)
- `rag/retrieval.rs`: cosine similarity top-k
- Tools `fetch_pdfs`, `screen_fulltext`, `read_pdf`

### Fase 7 — Relatório
- `generate_report` tool: PRISMA flow diagram (Mermaid), tabela de incluídos, sumário por artigo
- Salva `.md` na pasta do projeto

### Fase 8 — Frontend
- **Hero.tsx**: seletor de pasta (`tauri-plugin-dialog`), sessões recentes
- **ChatLayout.tsx**: Sidebar (sessões) + ChatThread + ChatInput
- **ChatThread.tsx**: mapeia `messages` → `ContentBlockRenderer` por bloco
- **Generative UI**: ToolCallCard, MultiChoiceForm, PrismaFunnelCard, PaperCard, PaperBatchCard, CheckpointCard
- **chatStore.ts**: `_applyEvent` com todos os handlers do streaming
- **Settings.tsx**: formulários para cada provider LLM

---

## Verificação (end-to-end)

1. `pnpm tauri dev` — app abre na Hero page
2. Selecionar pasta de projeto → criar nova revisão → entra no chat
3. Enviar "Quero fazer uma revisão sobre X" → agente gera protocolo via `ask_user` multistep
4. Agente chama `search_papers` → ToolCallCard mostra progresso → PrismaFunnelCard aparece com N identificados
5. Agente pergunta via MultiChoiceForm se deve prosseguir → usuário confirma → checkpoint salvo
6. Triagem por título → PaperBatchCard mostra decisões → novo checkpoint
7. Download + fulltext → relatório `.md` gerado na pasta
8. Sidebar mostra a sessão; ao reabrir o app a conversa é restaurada
