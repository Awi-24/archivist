import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FormField } from "@/components/ui/form-field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { ModelSelect } from "@/components/settings/ModelSelect";
import { EMBED_DEFAULTS, embedProviderToApi, type EmbedProvider } from "@/lib/providers";
import { useT } from "@/i18n";
import { cn } from "@/lib/utils";

export function EmbeddingsCard({ className }: { className?: string }) {
  const { t } = useT();
  const [provider, setProvider] = useState<EmbedProvider>("lmstudio");
  const [baseUrl, setBaseUrl] = useState(EMBED_DEFAULTS.lmstudio.baseUrl);
  const [model, setModel] = useState(EMBED_DEFAULTS.lmstudio.model);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    Promise.all([
      invoke<string | null>("cmd_get_setting", { key: "rag.embed_provider" }),
      invoke<string | null>("cmd_get_setting", { key: "rag.embed_base_url" }),
      invoke<string | null>("cmd_get_setting", { key: "rag.embed_model" }),
    ])
      .then(([p, url, m]) => {
        const prov: EmbedProvider = p === "ollama" ? "ollama" : "lmstudio";
        setProvider(prov);
        setBaseUrl(url ?? EMBED_DEFAULTS[prov].baseUrl);
        setModel(m ?? EMBED_DEFAULTS[prov].model);
      })
      .catch(console.error);
  }, []);

  const onProviderChange = (value: EmbedProvider) => {
    setProvider(value);
    setBaseUrl(EMBED_DEFAULTS[value].baseUrl);
    setModel(EMBED_DEFAULTS[value].model);
  };

  const save = async () => {
    setSaving(true);
    try {
      await invoke("cmd_set_setting", { key: "rag.embed_provider", value: embedProviderToApi(provider) });
      await invoke("cmd_set_setting", { key: "rag.embed_base_url", value: baseUrl.trim() });
      await invoke("cmd_set_setting", { key: "rag.embed_model", value: model.trim() });
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Card className={cn(className)}>
      <CardHeader>
        <CardTitle>{t("settings.embedTitle")}</CardTitle>
        <CardDescription>{t("settings.embedDesc")}</CardDescription>
      </CardHeader>
      <CardContent className="grid gap-4 md:grid-cols-2">
        <FormField label={t("settings.embedProvider")}>
          <Select value={provider} onValueChange={(v) => onProviderChange(v as EmbedProvider)}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="lmstudio">{t("settings.embedProviderOpenAi")}</SelectItem>
              <SelectItem value="ollama">{t("settings.embedProviderOllama")}</SelectItem>
            </SelectContent>
          </Select>
        </FormField>

        <FormField label={t("settings.embedBaseUrl")}>
          <Input
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            placeholder={
              provider === "ollama" ? t("settings.embedOllamaDefault") : t("settings.embedOpenAiDefault")
            }
          />
        </FormField>

        <FormField label={t("settings.embedModel")} hint={t("settings.embedModelHint")} className="md:col-span-2">
          <ModelSelect
            provider={embedProviderToApi(provider)}
            baseUrl={baseUrl}
            value={model}
            onChange={setModel}
            embedOnly
            placeholder={EMBED_DEFAULTS[provider].model}
          />
        </FormField>

        <div className="md:col-span-2">
          <Button size="sm" onClick={save} disabled={saving}>
            {saving ? t("settings.saving") : saved ? t("settings.saved") : t("settings.saveEmbed")}
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
