import { useEffect, useState } from "react";
import * as api from "../api";
import type { AppSettings } from "../api/types";
import { Button, Card, Input, SectionLabel, Select, Spinner } from "../components/ui";
import { useSettingsStore } from "../stores/settingsStore";

const PROVIDER_OPTIONS = [
  { value: "openai", label: "LM Studio / OpenAI-compatible" },
  { value: "ollama", label: "Ollama" },
];

const PROVIDER_URLS: Record<string, string> = {
  ollama: "http://localhost:11434",
  openai: "http://localhost:1234",
};

// ── ModelSection ──────────────────────────────────────────────────────────────

function ModelSection({ prefix, label, settings, onChange }: {
  prefix: "t1" | "t2" | "t3" | "embed";
  label: string;
  settings: AppSettings;
  onChange: (key: keyof AppSettings, val: string) => void;
}) {
  const provKey  = `${prefix}_provider` as keyof AppSettings;
  const urlKey   = `${prefix}_url`      as keyof AppSettings;
  const modelKey = `${prefix}_model`    as keyof AppSettings;

  const provider = settings[provKey] as string;
  const url      = settings[urlKey]  as string;
  const model    = settings[modelKey] as string;

  const [models, setModels]     = useState<string[]>([]);
  const [fetching, setFetching] = useState(false);
  const [fetchErr, setFetchErr] = useState("");

  async function fetchModels(prov: string, u: string) {
    if (!u) return;
    setFetching(true);
    setFetchErr("");
    try {
      const list = await api.listModels(prov, u);
      setModels(list);
    } catch (e: unknown) {
      setFetchErr(String(e));
      setModels([]);
    } finally {
      setFetching(false);
    }
  }

  // Fetch on mount and when provider/url changes
  useEffect(() => {
    fetchModels(provider, url);
  }, [provider, url]);

  function handleProviderChange(val: string) {
    onChange(provKey, val);
    const knownUrls = Object.values(PROVIDER_URLS);
    if (!url || knownUrls.includes(url)) {
      onChange(urlKey, PROVIDER_URLS[val] ?? "");
    }
  }

  const modelOptions = [
    ...(model && !models.includes(model) ? [{ value: model, label: model }] : []),
    ...models.map(m => ({ value: m, label: m })),
  ];

  return (
    <Card>
      <SectionLabel>{label}</SectionLabel>
      <div className="flex flex-col gap-3">
        <div className="grid grid-cols-2 gap-3">
          <Select
            label="Provider"
            value={provider}
            onChange={e => handleProviderChange(e.target.value)}
            options={PROVIDER_OPTIONS}
          />
          <div className="flex gap-1 items-end">
            <Input
              label="Base URL"
              className="flex-1"
              value={url}
              onChange={e => onChange(urlKey, e.target.value)}
              placeholder={PROVIDER_URLS[provider] ?? ""}
            />
            <button
              title="Refresh model list"
              onClick={() => fetchModels(provider, url)}
              disabled={fetching}
              className="neo-btn px-2 py-1.5 mb-0 self-end bg-surface text-ink text-xs"
            >
              {fetching ? <Spinner size={12} /> : "↻"}
            </button>
          </div>
        </div>

        {/* Model: dropdown if models available, else free text */}
        {modelOptions.length > 0 ? (
          <Select
            label="Model"
            value={model}
            onChange={e => onChange(modelKey, e.target.value)}
            options={[{ value: "", label: "— select model —" }, ...modelOptions]}
          />
        ) : (
          <div className="flex flex-col gap-1">
            <Input
              label="Model"
              value={model}
              onChange={e => onChange(modelKey, e.target.value)}
              placeholder={fetching ? "Fetching models…" : fetchErr ? "Enter model name manually" : "No models found — enter manually"}
            />
            {fetchErr && (
              <span className="text-[10px] font-mono text-danger">{fetchErr}</span>
            )}
          </div>
        )}
      </div>
    </Card>
  );
}

// ── Settings view ─────────────────────────────────────────────────────────────

export function Settings() {
  const { setSettings } = useSettingsStore();
  const [local, setLocal] = useState<AppSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api.getSettings().then(s => { setLocal(s); setSettings(s); }).catch(console.error);
  }, []);

  function update(key: keyof AppSettings, val: string) {
    setLocal(s => s ? { ...s, [key]: val } : s);
  }

  function updateProjectDir(dir: string) {
    setLocal(s => {
      if (!s) return s;
      const updated = { ...s, project_dir: dir };
      if (!s.pdf_dir || s.pdf_dir === `${s.project_dir}/pdfs`) updated.pdf_dir = `${dir}/pdfs`;
      if (!s.log_dir || s.log_dir === `${s.project_dir}/logs`) updated.log_dir = `${dir}/logs`;
      return updated;
    });
  }

  async function handleSave() {
    if (!local) return;
    setError("");
    try {
      await api.saveSettings(local);
      setSettings(local);
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (e: unknown) { setError(String(e)); }
  }

  async function pickDir() {
    const path = await api.pickDirectory();
    if (path) updateProjectDir(path);
  }

  if (!local) return <div className="p-6 text-muted font-mono text-sm">Loading settings…</div>;

  return (
    <div className="h-full overflow-y-auto">
      <div className="p-4 flex flex-col gap-4 pb-8">
        <SectionLabel>SETTINGS</SectionLabel>

        {/* Project */}
        <Card>
          <SectionLabel>PROJECT</SectionLabel>
          <div className="flex flex-col gap-3">
            <div className="flex gap-2 items-end">
              <Input
                label="Project Directory"
                className="flex-1"
                value={local.project_dir}
                onChange={e => updateProjectDir(e.target.value)}
              />
              <Button variant="outline" size="sm" onClick={pickDir}>CHOOSE</Button>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <Input label="PDF Directory" value={local.pdf_dir} onChange={e => update("pdf_dir", e.target.value)} />
              <Input label="Log Directory" value={local.log_dir} onChange={e => update("log_dir", e.target.value)} />
            </div>
            <Input
              label="Unpaywall Email"
              type="email"
              value={local.unpaywall_email}
              onChange={e => update("unpaywall_email", e.target.value)}
              placeholder="researcher@university.edu"
            />
          </div>
        </Card>

        <ModelSection prefix="t1"    label="T1 — TITLE SCREENING"    settings={local} onChange={update} />
        <ModelSection prefix="t2"    label="T2 — ABSTRACT SCREENING" settings={local} onChange={update} />
        <ModelSection prefix="t3"    label="T3 — FULLTEXT SCREENING" settings={local} onChange={update} />
        <ModelSection prefix="embed" label="EMBEDDINGS"               settings={local} onChange={update} />

        {error && <p className="text-xs text-danger font-mono border border-danger p-2">{error}</p>}

        <div className="flex gap-2 pt-2 border-t border-ink/20">
          <Button onClick={handleSave} variant={saved ? "accent" : "primary"}>
            {saved ? "SAVED ✓" : "SAVE SETTINGS"}
          </Button>
        </div>
      </div>
    </div>
  );
}
