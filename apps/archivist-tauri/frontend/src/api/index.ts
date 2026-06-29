import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings, FetchReport, IndexReport, PdfEntry,
  Record, Review, ScreeningEventLog, ScreeningReport, SearchReport,
} from "./types";

// ── Settings ──────────────────────────────────────────────────────────────────

export const getSettings = () => invoke<AppSettings>("get_settings");
export const saveSettings = (settings: AppSettings) => invoke<void>("save_settings", { settings });
export const pickDirectory = () => invoke<string | null>("pick_directory");
export const setProjectDir = (path: string) => invoke<void>("set_project_dir", { path });

// ── Reviews ───────────────────────────────────────────────────────────────────

export const listReviews = () => invoke<Review[]>("list_reviews");
export const createReview = (title: string, question: string, inclusion: string[], exclusion: string[]) =>
  invoke<Review>("create_review", { title, question, inclusion, exclusion });
export const getReview = (id: string) => invoke<Review | null>("get_review", { id });

// ── Records ───────────────────────────────────────────────────────────────────

export const countRecordsByState = (reviewId: string) =>
  invoke<[string, number][]>("count_records_by_state", { reviewId });
export const getRecordsByState = (reviewId: string, screeningState: string) =>
  invoke<Record[]>("get_records_by_state", { reviewId, screeningState });
export const updateRecordState = (recordId: string, newState: string) =>
  invoke<void>("update_record_state", { recordId, newState });
export const getScreeningEvents = (reviewId: string) =>
  invoke<ScreeningEventLog[]>("get_screening_events", { reviewId });
export const saveManualDecision = (recordId: string, decision: string, rationale: string) =>
  invoke<void>("save_manual_decision", { recordId, decision, rationale });

// ── Search ────────────────────────────────────────────────────────────────────

export const runSearch = (reviewId: string, source: string, query: string, limit: number, email?: string) =>
  invoke<SearchReport>("run_search", { reviewId, source, query, limit, email });

// ── Screening ─────────────────────────────────────────────────────────────────

export const runScreenTitles = (reviewId: string) =>
  invoke<ScreeningReport>("run_screen_titles", { reviewId });
export const runScreenAbstracts = (reviewId: string) =>
  invoke<ScreeningReport>("run_screen_abstracts", { reviewId });
export const runScreenFulltext = (reviewId: string) =>
  invoke<ScreeningReport>("run_screen_fulltext", { reviewId });

// ── Fetch & Index ─────────────────────────────────────────────────────────────

export const runFetchPdfs = (reviewId: string) =>
  invoke<FetchReport>("run_fetch_pdfs", { reviewId });
export const runIndexPdfs = (reviewId: string) =>
  invoke<IndexReport>("run_index_pdfs", { reviewId });
export const getDownloadedPdfs = (reviewId: string) =>
  invoke<PdfEntry[]>("get_downloaded_pdfs", { reviewId });

// ── Export ────────────────────────────────────────────────────────────────────

export const exportRis = (reviewId: string, all: boolean) =>
  invoke<string>("export_ris", { reviewId, all });
export const exportBib = (reviewId: string, all: boolean) =>
  invoke<string>("export_bib", { reviewId, all });
export const exportCsv = (reviewId: string, all: boolean) =>
  invoke<string>("export_csv", { reviewId, all });
export const exportAudit = (reviewId: string) =>
  invoke<string>("export_audit", { reviewId });
export const getPrismaFlow = (reviewId: string) =>
  invoke<string>("get_prisma_flow", { reviewId });
export const getPrismaMermaid = (reviewId: string) =>
  invoke<string>("get_prisma_mermaid", { reviewId });
export const saveExportFile = (content: string, filename: string) =>
  invoke<void>("save_export_file", { content, filename });

// ── Models ────────────────────────────────────────────────────────────────────

export const listModels = (provider: string, url: string) =>
  invoke<string[]>("list_models", { provider, url });

// ── Chat ──────────────────────────────────────────────────────────────────────

export const chatCompletion = (
  reviewId: string,
  messages: { role: string; content: string }[],
  systemContext?: string,
) => invoke<string>("chat_completion", { reviewId, messages, systemContext });
