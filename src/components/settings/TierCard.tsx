import { useState } from "react";
import { CheckCircle, Loader2, XCircle } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FormField } from "@/components/ui/form-field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { ModelSelect } from "@/components/settings/ModelSelect";
import { PROVIDER_DEFAULTS, type ProviderName } from "@/lib/providers";
import { useT } from "@/i18n";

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

const TIER_KEYS: Record<string, "tierT2" | "tierT3" | "tierT4"> = {
  t2: "tierT2",
  t3: "tierT3",
  t4: "tierT4",
};

export function TierCard({ tier, initial }: { tier: string; initial: ProviderInfo }) {
  const { t } = useT();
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
    const defaults = PROVIDER_DEFAULTS[name as ProviderName];
    setCfg((c) => ({
      ...c,
      name,
      model: defaults?.model ?? c.model,
      base_url: defaults?.base_url ?? "",
    }));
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
  const tierLabelKey = TIER_KEYS[tier];

  return (
    <Card>
      <CardHeader>
        <CardTitle className="text-base">{tierLabelKey ? t(`settings.${tierLabelKey}`) : tier}</CardTitle>
        <CardDescription>
          {t("settings.tier")} {tier.toUpperCase()}
        </CardDescription>
      </CardHeader>
      <CardContent className="stack-section">
        <FormField label={t("settings.provider")}>
          <Select value={cfg.name} onValueChange={handleProviderChange}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="ollama">{t("settings.providers.ollama")}</SelectItem>
              <SelectItem value="lmstudio">{t("settings.providers.lmstudio")}</SelectItem>
              <SelectItem value="openai">{t("settings.providers.openai")}</SelectItem>
              <SelectItem value="anthropic">{t("settings.providers.anthropic")}</SelectItem>
            </SelectContent>
          </Select>
        </FormField>

        {showBaseUrl && (
          <FormField label={t("settings.baseUrl")}>
            <Input
              value={cfg.base_url}
              onChange={(e) => set({ base_url: e.target.value })}
              placeholder={PROVIDER_DEFAULTS[cfg.name as ProviderName]?.base_url ?? "http://localhost:11434"}
            />
          </FormField>
        )}

        {showApiKey && (
          <FormField label={t("settings.apiKey")}>
            <Input
              type="password"
              value={cfg.api_key}
              onChange={(e) => set({ api_key: e.target.value })}
              placeholder="sk-…"
            />
          </FormField>
        )}

        <FormField label={t("settings.model")}>
          <ModelSelect
            provider={cfg.name}
            baseUrl={cfg.base_url}
            apiKey={cfg.api_key}
            value={cfg.model}
            onChange={(model) => set({ model })}
            placeholder={PROVIDER_DEFAULTS[cfg.name as ProviderName]?.model}
          />
        </FormField>

        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" onClick={save} disabled={saving || testing}>
            {saving ? t("settings.saving") : t("settings.save")}
          </Button>
          <Button size="sm" variant="outline" onClick={test} disabled={saving || testing}>
            {testing ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : t("settings.test")}
          </Button>
          {testResult && (
            <span
              className={`flex items-center gap-1 font-mono text-xs ${testResult.ok ? "text-success" : "text-destructive"}`}
            >
              {testResult.ok ? <CheckCircle className="h-3.5 w-3.5" /> : <XCircle className="h-3.5 w-3.5" />}
              {testResult.msg}
            </span>
          )}
        </div>
      </CardContent>
    </Card>
  );
}
