## Learned User Preferences



- User sometimes communicates in Portuguese (PT/EN mix).

- Default UI language is English; Portuguese available in Settings.

- Prefer full end-to-end pipeline runs (search through PDFs/report) to validate changes, not partial stages.

- LLM inference via Ollama; embeddings via user-configured OpenAI-compat provider/model (not Ollama for embeddings).

- Agent should prefer `ask_user` / generative UI blocks over open-ended text questions when gathering decisions.

- When implementing from an attached plan, do not edit the plan file itself.

- Use phase-specific agents/skills (`archivist-phase-N`) for phased implementation work.

- Custom in-app title bar (mac-style window controls on the right), not native Windows chrome.

- UI should be responsive to window resize.

- User dislikes captcha/webview popup windows for PDF fetch; official sources and manual-download guidance only.

- `ask_user` choice UI should be visually separate from agent message body; user selections should render as user message bubbles.



## Learned Workspace Facts



- Package manager: npm (pnpm is not available on this machine).

- Stack: Tauri 2 + React 19 + TypeScript + Zustand + Tailwind/shadcn; backend Rust + sqlx (SQLite).

- Dev: `npm install` then `npm run tauri dev`.

- E2E pipeline test: `cargo run --manifest-path src-tauri/Cargo.toml --bin pipeline_test`; artifacts under repo root `teste/` (DB, `projeto/`, PDFs, report). Env: `ARCHIVIST_TEST_QUERY`, `ARCHIVIST_TEST_MAX_PAPERS`, `ARCHIVIST_TEST_RESEARCH_QUESTION`, `ARCHIVIST_TEST_INCLUSION_CRITERIA`, `ARCHIVIST_TEST_MIN_YEAR`, `ARCHIVIST_TEST_USE_FIXTURES`, `OLLAMA_MODEL`, `LM_STUDIO_URL`, `EMBED_MODEL`.

- Default Ollama model for tests: `gemma4:31b-cloud`; default embedding model: `text-embedding-nomic-embed-text-v1.5` at `http://localhost:1234/v1`.

- Agent streaming uses `Channel<AgentEvent>` on backend and `chatStore._applyEvent` on frontend; in-progress tool indicator persists when navigating away and back to the same review.

- RAG uses parent/child paragraph chunking, multi-query retrieval, and neighbor expansion for full-text screening.

- Project scaffold: `.archivist/` (DB, PDFs, logs, protocols, results) is created once inside the user-selected folder (no nested `.archivist`). Project name = new folder name; path = parent directory.

- Multiple review chats per project; chats are scoped to the selected project folder. Default chat title is `{folder}-{n}` (user-renamable).

- Pair review panel: human include/exclude choice overrides LLM screening at each stage.

- Guide view documents usage, app version, and GitHub profile `Awi-24`.

- PDF fetch uses official sources only (OA URL, arXiv, Unpaywall, publisher pages); failures include manual-download hints for the user.

- `get_stats` is text-only; PRISMA funnel cards come from screening/search tools, not `get_stats`.


