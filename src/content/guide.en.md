# What is Archivist?

Archivist is a desktop application for **PRISMA-aligned systematic literature reviews**. An AI agent guides you through each stage via chat — from scoping the research question to generating a structured report.

**Version 0.1.0-alpha.1** — early release. The core pipeline works end-to-end with local Ollama + an embedding server; expect UI and performance rough edges.

## Getting started

1. **Create or open a project** from the home screen. Each review lives in a folder with a `.archivist/` scaffold. You can open **multiple chats** for the same project.
2. **Configure Settings** — LLM providers (Ollama, LM Studio, OpenAI, Anthropic), literature API keys, and your email for polite-pool access (stored locally only).
3. **Start a conversation** — describe your topic. The agent uses structured choices (`ask_user`) and visual panels to keep the workflow rigorous.
4. Use the **Pair review** side panel to compare AI vs human screening decisions when you want dual review.

## PRISMA workflow

| Stage | Goal | Tool(s) |
|-------|------|---------|
| 1. Protocol & question | Scope topic, PICO, inclusion/exclusion | `ask_user`, `save_review_plan` |
| 2. Search | Retrieve records from databases | `search_papers` |
| 3. Deterministic filter | Fast rules (year, abstract required) | `filter_deterministic` |
| 4. Title screening | LLM batch screen on titles (T2) | `screen_titles` |
| 5. Abstract screening | LLM screen abstracts (T3) | `screen_abstracts` |
| 6. PDF acquisition | Download OA PDFs, chunk, embed for RAG | `fetch_pdfs` |
| 7. Full-text screening | RAG + LLM eligibility on full text | `screen_fulltext` |
| 8. Synthesis & report | PRISMA diagram, table, summaries | `generate_report` |

Use `get_stats` after search and each screening stage for **text counts** in chat. The **PRISMA funnel chart** appears automatically when screening tools run (`filter_deterministic`, `screen_*`) — not from `get_stats`. Use `save_checkpoint` anytime to snapshot progress.

## Agent tools

- **`ask_user`** — multiple-choice questions for methodological forks (rendered as interactive UI, separate from chat text)
- **`save_review_plan`** — persist research question and criteria
- **`search_papers`** — query literature sources (max 2000 per source)
- **`filter_deterministic`** — min/max year, require abstract
- **`screen_titles`** / **`screen_abstracts`** / **`screen_fulltext`** — LLM screening stages
- **`fetch_pdfs`** — download and index PDFs from **official sources** (OA metadata, arXiv, Unpaywall, publishers)
- **`read_pdf`** — inspect retrieved chunks for one paper
- **`get_stats`** — paper counts as text (no funnel card)
- **`save_checkpoint`** — named snapshot
- **`generate_report`** — markdown report to `.archivist/results/`

## PDF acquisition

`fetch_pdfs` only uses legitimate open-access paths. When a PDF is paywalled or unavailable, the agent will suggest **manual download** steps (publisher page, institutional access, author request). Place downloaded files in `.archivist/pdfs/` using the expected filename pattern, then re-run indexing or continue screening.

## Generative UI

The chat renders rich blocks from tool results:

- **PRISMA funnel** — horizontal bar chart after screening tools (`filter_deterministic`, `screen_titles`, `screen_abstracts`, `screen_fulltext`)
- **Paper batch** — sample list after `search_papers`
- **Paper cards** — individual screening decisions
- **Report card** — path and preview after `generate_report`
- **Checkpoint badge** — snapshot confirmation
- **Multi-choice** — interactive `ask_user` prompts

## Literature sources

| Source | Requirements |
|--------|----------------|
| `openalex` | Optional API key; email recommended |
| `semantic_scholar` | Optional API key |
| `pubmed` | Email required |
| `crossref` | Email recommended |
| `ieee` | IEEE API key required |
| `brave` | Brave Search API key |
| `duckduckgo` | No key (fallback only) |
| `scholar_web` | Brave and/or Serper/Tavily |
| `web` | Serper and/or Tavily |

Configure keys in **Settings** before large searches.

## LLM tiers

| Tier | Role |
|------|------|
| **T2** | Fast title screening |
| **T3** | Abstract screening and main chat |
| **T4** | Full-text and heavy tasks |

## Embeddings & RAG

Full-text screening uses **vector embeddings** for PDF chunk retrieval. Configure your provider in **Settings → Embeddings (RAG)**:

- **Ollama** — any embedding model via `/api/embeddings`
- **OpenAI-compatible** — LM Studio, vLLM, or any server with a `/v1/embeddings` endpoint

Use whichever model you already have installed; Archivist does not lock you to a specific vendor.

## Project structure

```
your-project/
  .archivist/
    db/
      README.md
      project_snapshot.json   # exported on session changes / save_review_plan
      checkpoints/            # one JSON per save_checkpoint
    protocols/
      README.md
      current.md              # latest protocol (after save_review_plan)
      versions/
        manifest.json         # version index
        v0001_…md             # immutable protocol revisions
    pdfs/                     # downloaded or manually added papers
    results/                  # PRISMA reports
    logs/                     # JSONL pipeline logs
    project_context.json      # lightweight review summary for the agent
    reviews.json              # chat session IDs for this folder
    manifest.json             # scaffold layout metadata
```

## Alpha notes

- Tool-running indicators persist when you navigate away from chat and return during a stream.
- Pair review opens in the right panel or a dedicated window for faster adjudication.
- Report bugs and feedback on [GitHub](https://github.com/Awi-24/archivist/issues).

## Tips

- Save checkpoints before major stage changes
- Configure API keys and email before `search_papers`
- Let the agent use `ask_user` — structured choices reduce ambiguity
- Refer to on-screen funnel cards instead of duplicating counts in chat
- Keep Ollama and your embedding server running during long reviews
