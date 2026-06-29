export interface Review {
  id: string;
  title: string;
  research_question: string;
  inclusion_criteria: string[];
  exclusion_criteria: string[];
  created_at: string;
}

export interface Record {
  id: string;
  review_id: string;
  title: string;
  authors: string[];
  year: number | null;
  doi: string | null;
  abstract_text: string | null;
  source: string;
  source_id: string;
  screening_state: string;
  created_at: string;
}

export interface ScreeningEventLog {
  record_id: string;
  record_title: string;
  phase: string;
  decision: string;
  model: string | null;
  rationale: string | null;
  created_at: string;
}

export interface ScreeningReport {
  total: number;
  included: number;
  excluded: number;
  uncertain: number;
  errors: number;
}

export interface FetchReport {
  total: number;
  downloaded: number;
  closed_access: number;
  no_doi: number;
  failed: number;
}

export interface IndexReport {
  total: number;
  indexed: number;
  extraction_failed: number;
  embedding_failed: number;
  chunks_created: number;
}

export interface SearchReport {
  fetched: number;
  saved: number;
  skipped: number;
}

export interface PdfEntry {
  record_id: string;
  record_title: string;
  local_path: string;
  status: string;
}

// ── Chat Generative UI ────────────────────────────────────────────────────────

export type ToolStatus = "running" | "ok" | "error";

export interface ToolCallBlock {
  kind: "tool_call";
  id: string;
  name: string;          // internal name
  display: string;       // human label
  argsLabel: string;     // one-line summary of args
  status: ToolStatus;
  result?: StatsBlock | TextBlock | string;
}

export interface StatsBlock {
  kind: "stats";
  counts: Record<string, number>;
}

export interface TextBlock {
  kind: "text";
  content: string;
}

export interface ActionBlock {
  kind: "actions";
  items: { label: string; id: string }[];
}

export interface WizardBlock {
  kind: "wizard";
  step: number;
  total: number;
  question: string;
  field: string;
  hint?: string;
}

export type MsgBlock = TextBlock | ToolCallBlock | StatsBlock | ActionBlock | WizardBlock;

export interface ChatMsg {
  id: string;
  role: "user" | "assistant" | "system";
  blocks: MsgBlock[];
}

export interface AppSettings {
  project_dir: string;
  pdf_dir: string;
  log_dir: string;
  unpaywall_email: string;
  t1_provider: string;
  t1_url: string;
  t1_model: string;
  t2_provider: string;
  t2_url: string;
  t2_model: string;
  t3_provider: string;
  t3_url: string;
  t3_model: string;
  embed_provider: string;
  embed_url: string;
  embed_model: string;
}

export interface ScreeningProgressEvent {
  current: number;
  total: number;
  title: string;
  label: string;
  phase: "t1" | "t2" | "t3";
}

export interface FetchProgressEvent {
  current: number;
  total: number;
  title: string;
  status: string;
}

export interface IndexProgressEvent {
  current: number;
  total: number;
  path: string;
  status: string;
}
