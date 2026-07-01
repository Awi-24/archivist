# Archivist

**Alpha release (v0.1.0-alpha.1)** — desktop app for **PRISMA-aligned systematic literature reviews**, powered by a conversational AI agent. Search scholarly databases, screen records through a structured funnel, fetch open-access PDFs from official sources, run RAG-based full-text screening, and generate PRISMA reports — guided step by step in chat.

---

## For users

### Install

Download the installer for your platform from **[Releases](https://github.com/Awi-24/archivist/releases)** (`.msi` / `.exe` on Windows, `.dmg` on macOS, `.AppImage` or `.deb` on Linux).

### Alpha scope

This is an early alpha. Expect rough edges, evolving UI, and the need to tune local models. Core workflow is functional end-to-end when Ollama and an embedding server are running. Feedback via [GitHub Issues](https://github.com/Awi-24/archivist/issues) is welcome.

**Known limitations**

- PDFs are fetched from **official sources only** (Open Access links, arXiv, Unpaywall, publisher pages). Paywalled papers require manual download into `.archivist/pdfs/`.
- Large reviews are slow on local hardware; start with smaller searches to validate your setup.
- Pair review and multi-chat per project are supported, but UX is still maturing.

### What you need (besides Archivist)

Archivist runs AI **locally** on your machine. Before your first review:

| Requirement | Purpose |
|-------------|---------|
| [Ollama](https://ollama.com/) | Chat model for the agent and screening (e.g. `gemma4:31b-cloud`) |
| [LM Studio](https://lmstudio.ai/) or any **OpenAI-compatible** server | Embeddings for PDF search (default: `http://localhost:1234/v1`) |

1. Install and start **Ollama**, then pull a model: `ollama pull gemma4:31b-cloud`
2. Install **LM Studio**, load an embedding model (e.g. `text-embedding-nomic-embed-text-v1.5`), and start the local server on port **1234**
3. Launch **Archivist**

Optional: add API keys and your email under **Settings → Literature APIs** for faster search (OpenAlex polite pool, PubMed, Crossref, IEEE, Brave, etc.). Your email is stored locally and never sent to Archivist servers.

### First review

1. **Create project** or **Open project** on the welcome screen
2. Choose a folder on disk — Archivist creates `.archivist/` inside it for PDFs, reports, logs, and protocols
3. Open **Settings** and confirm LLM + embedding providers; set your email for literature APIs
4. In chat, describe what you want to study; the agent will help shape the research question and inclusion criteria via structured prompts (`ask_user`)
5. Follow the guided PRISMA stages (search → screen → full text → report)
6. Use the **Pair review** panel on the right to reconcile AI vs human screening decisions when needed

The agent shows **visual progress** (PRISMA funnel after screening tools, paper lists, report cards) as each step runs. `get_stats` returns text counts only — it does not duplicate the funnel chart.

### Your project folder

```
my-review/
└── .archivist/
    ├── db/                     # JSON snapshots (project_snapshot.json, checkpoints/)
    ├── pdfs/                   # downloaded full-text PDFs (or manual drops)
    ├── results/                # PRISMA reports (.md)
    ├── logs/                   # JSONL pipeline logs per review
    └── protocols/
        ├── current.md          # latest protocol
        └── versions/           # versioned protocol history
```

Session history and paper metadata are stored in the app’s local SQLite database (`%APPDATA%/com.archivist.app/` on Windows). Large artifacts live under `.archivist/` in the folder you picked. You can run **multiple chats** against the same project folder.

### Tips

- Keep Ollama and LM Studio running while you use Archivist
- Configure **Settings → Literature APIs** (email + keys) before large searches
- Use **Open project** to continue a review later from the same folder
- If `fetch_pdfs` cannot find a PDF, follow the agent’s manual-download hints and place files in `.archivist/pdfs/`
- Read the in-app **Guide** (sidebar) for the full tool reference

---

## For developers

### Stack

| Layer | Tech |
|-------|------|
| Desktop | [Tauri 2](https://v2.tauri.app/) |
| Frontend | React 19, TypeScript, Vite, Zustand, Tailwind, shadcn/ui |
| Backend | Rust, sqlx (SQLite) |
| LLM | Ollama |
| Embeddings | LM Studio OpenAI-compatible API |

### Prerequisites

- [Node.js](https://nodejs.org/) (npm)
- [Rust](https://rustup.rs/)
- Ollama + LM Studio (same as end users, for local testing)

### Run from source

```bash
npm install
npm run tauri dev
```

### Build installers

```bash
npm run tauri build
```

Bundles are written under `src-tauri/target/release/bundle/` (format depends on OS). Tag releases as `v0.1.0-alpha.1` (or later) on GitHub before uploading artifacts.

### IDE

VS Code / Cursor with [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) and [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer). The workspace links the crate at `src-tauri/Cargo.toml`.

### Agent pipeline

The chat agent drives these tools in order:

1. `save_review_plan` — research question + inclusion/exclusion criteria  
2. `search_papers` — literature databases  
3. `filter_deterministic` — year / abstract rules  
4. `screen_titles` / `screen_abstracts` — LLM screening (+ PRISMA funnel UI)  
5. `fetch_pdfs` — official OA PDFs + embeddings  
6. `screen_fulltext` — RAG + LLM (+ funnel UI)  
7. `generate_report` — PRISMA markdown + Mermaid  

Streaming uses `Channel<AgentEvent>` on the backend and `chatStore._applyEvent` on the frontend.

### E2E pipeline test

Headless full-pipeline run (no UI):

```bash
# Live run
export ARCHIVIST_TEST_QUERY="your search query"
export ARCHIVIST_TEST_RESEARCH_QUESTION="your research question"
export ARCHIVIST_TEST_INCLUSION_CRITERIA="your inclusion criteria"
export OLLAMA_MODEL="gemma4:31b-cloud"
export LM_STUDIO_URL="http://localhost:1234/v1"
export EMBED_MODEL="text-embedding-nomic-embed-text-v1.5"

cargo run --manifest-path src-tauri/Cargo.toml --bin pipeline_test
```

Offline fixtures (no live APIs):

```bash
export ARCHIVIST_TEST_USE_FIXTURES=1
cargo run --manifest-path src-tauri/Cargo.toml --bin pipeline_test
```

Output: `teste/` (DB, `projeto/`, PDFs, report) — gitignored.

| Variable | Description |
|----------|-------------|
| `ARCHIVIST_TEST_MAX_PAPERS` | Max papers (default `10`) |
| `ARCHIVIST_TEST_MIN_YEAR` | Min publication year filter |
| `ARCHIVIST_TEST_USE_FIXTURES` | `1` / `true` for offline dataset |

### Literature sources

Implemented in `src-tauri/src/sources/`: OpenAlex, Semantic Scholar, PubMed, Crossref, IEEE (key), Brave (key), DuckDuckGo, scholar_web, Serper/Tavily web search. PDF acquisition uses official URLs only — no grey-market mirrors.

---

## License

Private / unlicensed — see repository owner.
