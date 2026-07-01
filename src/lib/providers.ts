export type ProviderName = "ollama" | "lmstudio" | "openai" | "anthropic";

export type ProviderDefaults = {
  base_url: string;
  model: string;
};

export const PROVIDER_DEFAULTS: Record<ProviderName, ProviderDefaults> = {
  ollama: { base_url: "http://localhost:11434", model: "llama3.2:3b" },
  lmstudio: { base_url: "http://localhost:1234/v1", model: "local-model" },
  openai: { base_url: "https://api.openai.com/v1", model: "gpt-4o-mini" },
  anthropic: { base_url: "", model: "claude-haiku-4-5-20251001" },
};

export type EmbedProvider = "ollama" | "lmstudio";

export const EMBED_DEFAULTS: Record<EmbedProvider, { baseUrl: string; model: string }> = {
  ollama: { baseUrl: "http://localhost:11434", model: "nomic-embed-text" },
  lmstudio: { baseUrl: "http://localhost:1234/v1", model: "text-embedding-nomic-embed-text-v1.5" },
};

export function embedProviderToApi(provider: EmbedProvider): string {
  return provider === "ollama" ? "ollama" : "lmstudio";
}
