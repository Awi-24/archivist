import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { ArrowLeft, CheckCircle, XCircle, Loader2, KeyRound } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

type ProviderInfo = {
  tier: string;
  name: string;
  model: string;
  base_url?: string;
};

type TierConfig = {
  name: string;
  model: string;
  base_url: string;
  api_key: string;
};

type LiteratureApiStatus = {
  email: boolean;
  openalex_api_key: boolean;
  semantic_scholar_api_key: boolean;
  ieee_api_key: boolean;
  brave_api_key: boolean;
  serper_key: boolean;
  tavily_key: boolean;
};

const TIER_LABELS: Record<string, string> = {
  t2: "Triagem de títulos (rápido)",
  t3: "Triagem de abstracts / chat principal",
  t4: "Texto completo / tarefas pesadas",
};

const PROVIDER_DEFAULTS: Record<string, Partial<TierConfig>> = {
  ollama: { base_url: "http://localhost:11434", model: "llama3.2:3b" },
  lmstudio: { base_url: "http://localhost:1234/v1", model: "local-model" },
  openai: { base_url: "https://api.openai.com/v1", model: "gpt-4o-mini" },
  anthropic: { base_url: "", model: "claude-haiku-4-5-20251001" },
};

function TierCard({ tier, initial }: { tier: string; initial: ProviderInfo }) {
  const [cfg, setCfg] = useState<TierConfig>({
    name: initial.name,
    model: initial.model,
    base_url: initial.base_url ?? "",
    api_key: "",
  });
  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ ok: boolean; msg: string } | null>(null);

  const set = (patch: Partial<TierConfig>) => setCfg((c) => ({ ...c, ...patch }));

  const handleProviderChange = (name: string) => {
    const defaults = PROVIDER_DEFAULTS[name] ?? {};
    setCfg((c) => ({ ...c, name, ...defaults }));
    setTestResult(null);
  };

  const save = async () => {
    setSaving(true);
    try {
      await invoke("cmd_set_provider", {
        tier,
        name: cfg.name,
        model: cfg.model,
        baseUrl: cfg.base_url || null,
        apiKey: cfg.api_key || null,
      });
    } finally {
      setSaving(false);
    }
  };

  const test = async () => {
    setTesting(true);
    setTestResult(null);
    try {
      await save();
      const result = await invoke<string>("cmd_test_provider", { tier });
      setTestResult({ ok: true, msg: result.trim() || "OK" });
    } catch (e) {
      setTestResult({ ok: false, msg: String(e) });
    } finally {
      setTesting(false);
    }
  };

  const showBaseUrl = cfg.name !== "anthropic";
  const showApiKey = cfg.name === "openai" || cfg.name === "anthropic" || cfg.name === "lmstudio";

  return (
    <Card>
      <CardHeader>
        <CardTitle className="text-base">{TIER_LABELS[tier] ?? tier}</CardTitle>
        <CardDescription>Tier {tier.toUpperCase()}</CardDescription>
      </CardHeader>
      <CardContent className="space-y-3">
        <div>
          <label className="mb-1 block text-sm font-medium">Provider</label>
          <select
            className="w-full rounded-md border bg-background px-3 py-2 text-sm"
            value={cfg.name}
            onChange={(e) => handleProviderChange(e.target.value)}
          >
            <option value="ollama">Ollama (local)</option>
            <option value="lmstudio">LM Studio (local)</option>
            <option value="openai">OpenAI</option>
            <option value="anthropic">Anthropic</option>
          </select>
        </div>

        <div>
          <label className="mb-1 block text-sm font-medium">Modelo</label>
          <Input
            value={cfg.model}
            onChange={(e) => set({ model: e.target.value })}
            placeholder="llama3.2:3b"
          />
        </div>

        {showBaseUrl && (
          <div>
            <label className="mb-1 block text-sm font-medium">Base URL</label>
            <Input
              value={cfg.base_url}
              onChange={(e) => set({ base_url: e.target.value })}
              placeholder="http://localhost:11434"
            />
          </div>
        )}

        {showApiKey && (
          <div>
            <label className="mb-1 block text-sm font-medium">API Key</label>
            <Input
              type="password"
              value={cfg.api_key}
              onChange={(e) => set({ api_key: e.target.value })}
              placeholder="sk-…"
            />
          </div>
        )}

        <div className="flex items-center gap-2 pt-1">
          <Button size="sm" onClick={save} disabled={saving || testing}>
            {saving ? "Salvando…" : "Salvar"}
          </Button>
          <Button size="sm" variant="outline" onClick={test} disabled={saving || testing}>
            {testing ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : "Testar"}
          </Button>
          {testResult && (
            <span className={`flex items-center gap-1 text-xs ${testResult.ok ? "text-emerald-600" : "text-destructive"}`}>
              {testResult.ok ? <CheckCircle className="h-3.5 w-3.5" /> : <XCircle className="h-3.5 w-3.5" />}
              {testResult.msg}
            </span>
          )}
        </div>
      </CardContent>
    </Card>
  );
}

function ApiKeyField({
  label,
  hint,
  configured,
  value,
  onChange,
  placeholder,
}: {
  label: string;
  hint: string;
  configured: boolean;
  value: string;
  onChange: (v: string) => void;
  placeholder: string;
}) {
  return (
    <div>
      <div className="mb-1 flex items-center gap-2">
        <label className="text-sm font-medium">{label}</label>
        {configured && (
          <span className="flex items-center gap-1 text-xs text-emerald-600">
            <KeyRound className="h-3 w-3" />
            configurada
          </span>
        )}
      </div>
      <Input
        type="password"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={configured ? "••••••••  (deixe vazio para manter)" : placeholder}
      />
      <p className="mt-1 text-xs text-muted-foreground">{hint}</p>
    </div>
  );
}

function LiteratureApisCard({
  status,
  onSaved,
}: {
  status: LiteratureApiStatus | null;
  onSaved: () => void;
}) {
  const [openalex, setOpenalex] = useState("");
  const [semantic, setSemantic] = useState("");
  const [ieee, setIeee] = useState("");
  const [brave, setBrave] = useState("");
  const [serper, setSerper] = useState("");
  const [tavily, setTavily] = useState("");
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  const save = async () => {
    setSaving(true);
    try {
      await invoke("cmd_set_literature_api_keys", {
        openalexApiKey: openalex || null,
        semanticScholarApiKey: semantic || null,
        ieeeApiKey: ieee || null,
        braveApiKey: brave || null,
        serperKey: serper || null,
        tavilyKey: tavily || null,
      });
      setOpenalex("");
      setSemantic("");
      setIeee("");
      setBrave("");
      setSerper("");
      setTavily("");
      setSaved(true);
      onSaved();
      setTimeout(() => setSaved(false), 2000);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Card>
      <CardHeader>
        <CardTitle>Bases acadêmicas e busca web</CardTitle>
        <CardDescription>
          Chaves aumentam rate limits. Fontes web: Brave (recomendado), Serper, Tavily; DuckDuckGo
          funciona sem chave. Use <code className="text-xs">scholar_web</code> no agente para queries
          estilo Google Scholar. PDFs: OA, ArXiv e Unpaywall primeiro; Sci-Hub opcional como fallback.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <ApiKeyField
          label="OpenAlex API Key"
          hint="openalex.org/settings/api — até milhares de resultados com cursor"
          configured={status?.openalex_api_key ?? false}
          value={openalex}
          onChange={setOpenalex}
          placeholder="OA-…"
        />
        <ApiKeyField
          label="Semantic Scholar API Key"
          hint="semanticscholar.org/product/api — paper/search, até 1000/query"
          configured={status?.semantic_scholar_api_key ?? false}
          value={semantic}
          onChange={setSemantic}
          placeholder="SS-…"
        />
        <ApiKeyField
          label="IEEE Xplore API Key"
          hint="developer.ieee.org — Metadata Search API (200/página)"
          configured={status?.ieee_api_key ?? false}
          value={ieee}
          onChange={setIeee}
          placeholder="IEEE-…"
        />
        <ApiKeyField
          label="Brave Search API Key"
          hint="brave.com/search/api — Scholar-style via site:scholar.google.com e filetype:pdf"
          configured={status?.brave_api_key ?? false}
          value={brave}
          onChange={setBrave}
          placeholder="BSA-…"
        />
        <ApiKeyField
          label="Serper API Key (Google via API)"
          hint="serper.dev — busca web complementar"
          configured={status?.serper_key ?? false}
          value={serper}
          onChange={setSerper}
          placeholder="serper-…"
        />
        <ApiKeyField
          label="Tavily API Key (opcional)"
          hint="tavily.com — busca web complementar"
          configured={status?.tavily_key ?? false}
          value={tavily}
          onChange={setTavily}
          placeholder="tvly-…"
        />
        <Button size="sm" onClick={save} disabled={saving}>
          {saving ? "Salvando…" : saved ? "Salvo!" : "Salvar chaves"}
        </Button>
      </CardContent>
    </Card>
  );
}

function PdfFallbackCard() {
  const [scihubEnabled, setScihubEnabled] = useState(false);
  const [mirrors, setMirrors] = useState("");
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    invoke<string | null>("cmd_get_setting", { key: "pdf.scihub_enabled" })
      .then((v) => setScihubEnabled(v === "true" || v === "1"))
      .catch(console.error);
    invoke<string | null>("cmd_get_setting", { key: "pdf.scihub_mirrors" })
      .then((v) => { if (v) setMirrors(v); })
      .catch(console.error);
  }, []);

  const save = async () => {
    setSaving(true);
    try {
      await invoke("cmd_set_setting", {
        key: "pdf.scihub_enabled",
        value: scihubEnabled ? "true" : "false",
      });
      if (mirrors.trim()) {
        await invoke("cmd_set_setting", { key: "pdf.scihub_mirrors", value: mirrors.trim() });
      }
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Card>
      <CardHeader>
        <CardTitle>Fallback de PDF (Sci-Hub)</CardTitle>
        <CardDescription>
          Desativado por padrão. Quando ativo, o <code className="text-xs">fetch_pdfs</code> tenta
          Sci-Hub só depois de OA, ArXiv e Unpaywall — por DOI e, se falhar, pelo título do artigo.
          Espelhos separados por vírgula (ex.: <code className="text-xs">https://sci-hub.se/</code>).
          Verifique a legalidade no seu país antes de usar.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <label className="flex cursor-pointer items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={scihubEnabled}
            onChange={(e) => setScihubEnabled(e.target.checked)}
            className="h-4 w-4 rounded border"
          />
          Ativar fallback Sci-Hub
        </label>
        <div>
          <label className="mb-1 block text-sm font-medium">Espelhos (opcional)</label>
          <Input
            value={mirrors}
            onChange={(e) => setMirrors(e.target.value)}
            placeholder="https://sci-hub.se/, https://sci-hub.st/, https://sci-hub.ru/"
            disabled={!scihubEnabled}
          />
          <p className="mt-1 text-xs text-muted-foreground">
            Deixe vazio para usar espelhos padrão. Sci-Hub muda domínios com frequência.
          </p>
        </div>
        <Button size="sm" onClick={save} disabled={saving}>
          {saving ? "Salvando…" : saved ? "Salvo!" : "Salvar fallback PDF"}
        </Button>
      </CardContent>
    </Card>
  );
}

export function SettingsView() {
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [emailVal, setEmailVal] = useState("");
  const [emailSaved, setEmailSaved] = useState(false);
  const [litStatus, setLitStatus] = useState<LiteratureApiStatus | null>(null);

  const refreshLitStatus = () => {
    invoke<LiteratureApiStatus>("cmd_get_literature_api_status")
      .then(setLitStatus)
      .catch(console.error);
  };

  useEffect(() => {
    invoke<ProviderInfo[]>("cmd_list_providers").then(setProviders).catch(console.error);
    invoke<string | null>("cmd_get_setting", { key: "user.email" })
      .then((v) => { if (v) setEmailVal(v); })
      .catch(console.error);
    refreshLitStatus();
  }, []);

  const saveEmail = async () => {
    await invoke("cmd_set_setting", { key: "user.email", value: emailVal });
    setEmailSaved(true);
    setTimeout(() => setEmailSaved(false), 2000);
  };

  return (
    <div className="mx-auto max-w-2xl space-y-6 p-8">
      <div className="flex items-center gap-4">
        <Link to="/">
          <Button variant="ghost" size="sm">
            <ArrowLeft className="h-4 w-4" />
            Voltar
          </Button>
        </Link>
        <h1 className="text-2xl font-bold">Configurações</h1>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Identificação</CardTitle>
          <CardDescription>Email para acesso educativo em bases acadêmicas (ex: OpenAlex, Crossref)</CardDescription>
        </CardHeader>
        <CardContent className="flex gap-2">
          <Input
            type="email"
            value={emailVal}
            onChange={(e) => setEmailVal(e.target.value)}
            placeholder="seu@email.com"
            className="flex-1"
          />
          <Button onClick={saveEmail} size="sm">
            {emailSaved ? <CheckCircle className="h-4 w-4 text-emerald-600" /> : "Salvar"}
          </Button>
        </CardContent>
      </Card>

      <LiteratureApisCard status={litStatus} onSaved={refreshLitStatus} />

      <PdfFallbackCard />

      <div className="space-y-4">
        <h2 className="text-lg font-semibold">Providers LLM</h2>
        {providers.length === 0 ? (
          <p className="text-sm text-muted-foreground">Carregando…</p>
        ) : (
          providers.map((p) => <TierCard key={p.tier} tier={p.tier} initial={p} />)
        )}
      </div>
    </div>
  );
}
