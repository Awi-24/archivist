# O que é o Archivist?

O Archivist é um aplicativo desktop para **revisões sistemáticas alinhadas ao PRISMA**. Um agente de IA guia cada etapa via chat — do escopo da pergunta de pesquisa até a geração de um relatório estruturado.

**Versão 0.1.0-alpha.1** — release inicial. O pipeline principal funciona de ponta a ponta com Ollama local + servidor de embeddings; espere arestas na UI e no desempenho.

## Primeiros passos

1. **Crie ou abra um projeto** na tela inicial. Cada revisão fica em uma pasta com scaffold `.archivist/`. Você pode abrir **vários chats** no mesmo projeto.
2. **Configure em Settings** — providers LLM (Ollama, LM Studio, OpenAI, Anthropic), chaves de APIs de literatura e email para polite pool (armazenado apenas localmente).
3. **Inicie uma conversa** — descreva o tema. O agente usa escolhas estruturadas (`ask_user`) e painéis visuais para manter o fluxo rigoroso.
4. Use o painel **Pair review** à direita para comparar decisões de triagem IA vs humano quando quiser revisão dupla.

## Fluxo PRISMA

| Etapa | Objetivo | Ferramenta(s) |
|-------|----------|---------------|
| 1. Protocolo e pergunta | Escopo, PICO, critérios | `ask_user`, `save_review_plan` |
| 2. Busca | Recuperar registros | `search_papers` |
| 3. Filtro determinístico | Regras rápidas (ano, abstract) | `filter_deterministic` |
| 4. Triagem de títulos | LLM em títulos (T2) | `screen_titles` |
| 5. Triagem de abstracts | LLM em abstracts (T3) | `screen_abstracts` |
| 6. Aquisição de PDFs | Download, chunk, embed RAG | `fetch_pdfs` |
| 7. Texto completo | RAG + elegibilidade | `screen_fulltext` |
| 8. Síntese e relatório | Diagrama PRISMA, tabela | `generate_report` |

Use `get_stats` após busca e cada etapa de triagem para **contagens em texto** no chat. O **gráfico do funil PRISMA** aparece automaticamente quando ferramentas de triagem rodam (`filter_deterministic`, `screen_*`) — não via `get_stats`. Use `save_checkpoint` para snapshots.

## Ferramentas do agente

- **`ask_user`** — perguntas de múltipla escolha (UI interativa, separada do texto do chat)
- **`save_review_plan`** — salvar pergunta e critérios
- **`search_papers`** — buscar em bases (máx. 2000 por fonte)
- **`filter_deterministic`** — ano min/max, exigir abstract
- **`screen_titles`** / **`screen_abstracts`** / **`screen_fulltext`** — triagem LLM
- **`fetch_pdfs`** — baixar e indexar PDFs de **fontes oficiais** (OA, arXiv, Unpaywall, editoras)
- **`read_pdf`** — inspecionar chunks de um artigo
- **`get_stats`** — contagens em texto (sem card de funil)
- **`save_checkpoint`** — snapshot nomeado
- **`generate_report`** — relatório markdown em `.archivist/results/`

## Aquisição de PDFs

`fetch_pdfs` usa apenas caminhos legítimos de acesso aberto. Quando um PDF é pago ou indisponível, o agente sugere **download manual** (página da editora, acesso institucional, pedido ao autor). Coloque os arquivos em `.archivist/pdfs/` com o padrão de nome esperado e continue a triagem.

## UI generativa

- **Funil PRISMA** — gráfico após ferramentas de triagem (`filter_deterministic`, `screen_titles`, `screen_abstracts`, `screen_fulltext`)
- **Lote de artigos** — amostra após `search_papers`
- **Cards de artigo** — decisões de triagem
- **Card de relatório** — caminho e preview
- **Checkpoint** — confirmação de snapshot
- **Multi-choice** — prompts `ask_user` interativos

## Fontes de literatura

| Fonte | Requisitos |
|-------|------------|
| `openalex` | Chave opcional; email recomendado |
| `semantic_scholar` | Chave opcional |
| `pubmed` | Email obrigatório |
| `crossref` | Email recomendado |
| `ieee` | Chave IEEE obrigatória |
| `brave` | Chave Brave |
| `duckduckgo` | Sem chave (fallback) |
| `scholar_web` | Brave e/ou Serper/Tavily |
| `web` | Serper e/ou Tavily |

Configure chaves em **Settings** antes de buscas grandes.

## Tiers de LLM

| Tier | Papel |
|------|-------|
| **T2** | Triagem rápida de títulos |
| **T3** | Abstracts e chat principal |
| **T4** | Texto completo e tarefas pesadas |

## Embeddings & RAG

A triagem de texto completo usa **embeddings vetoriais** para recuperar trechos de PDF. Configure em **Settings → Embeddings (RAG)**:

- **Ollama** — qualquer modelo de embedding via `/api/embeddings`
- **OpenAI-compatível** — LM Studio, vLLM ou qualquer servidor com `/v1/embeddings`

Use o modelo que você já tiver instalado; o Archivist não prende você a um vendor específico.

## Estrutura do projeto

```
seu-projeto/
  .archivist/
    db/
      README.md
      project_snapshot.json   # exportado ao mudar sessões / save_review_plan
      checkpoints/            # um JSON por save_checkpoint
    protocols/
      README.md
      current.md              # protocolo mais recente (após save_review_plan)
      versions/
        manifest.json         # índice de versões
        v0001_…md             # revisões imutáveis do protocolo
    pdfs/
    results/
    logs/
    project_context.json
    reviews.json
    manifest.json
```

## Notas da alpha

- Indicadores de ferramenta em execução persistem ao sair do chat e voltar durante um stream.
- Pair review abre no painel direito ou em janela dedicada.
- Reporte bugs em [GitHub](https://github.com/Awi-24/archivist/issues).

## Dicas

- Salve checkpoints antes de mudanças grandes de etapa
- Configure chaves e email antes de `search_papers`
- Deixe o agente usar `ask_user` para reduzir ambiguidade
- Referencie os cards na tela em vez de repetir números no chat
- Mantenha Ollama e o servidor de embeddings rodando em revisões longas
