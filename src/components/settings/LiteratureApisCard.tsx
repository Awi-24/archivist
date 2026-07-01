import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ApiKeyField } from "./ApiKeyField";
import { useT } from "@/i18n";

export type LiteratureApiStatus = {
  email: boolean;
  openalex_api_key: boolean;
  semantic_scholar_api_key: boolean;
  ieee_api_key: boolean;
  brave_api_key: boolean;
  serper_key: boolean;
  tavily_key: boolean;
};

export function LiteratureApisCard({
  status,
  onSaved,
}: {
  status: LiteratureApiStatus | null;
  onSaved: () => void;
}) {
  const { t } = useT();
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
        <CardTitle>{t("settings.literatureTitle")}</CardTitle>
        <CardDescription>{t("settings.literatureDesc")}</CardDescription>
      </CardHeader>
      <CardContent className="stack-section">
        <ApiKeyField
          label={t("settings.keys.openalex")}
          hint={t("settings.hints.openalex")}
          configured={status?.openalex_api_key ?? false}
          value={openalex}
          onChange={setOpenalex}
          placeholder="OA-…"
        />
        <ApiKeyField
          label={t("settings.keys.semantic")}
          hint={t("settings.hints.semantic")}
          configured={status?.semantic_scholar_api_key ?? false}
          value={semantic}
          onChange={setSemantic}
          placeholder="SS-…"
        />
        <ApiKeyField
          label={t("settings.keys.ieee")}
          hint={t("settings.hints.ieee")}
          configured={status?.ieee_api_key ?? false}
          value={ieee}
          onChange={setIeee}
          placeholder="IEEE-…"
        />
        <ApiKeyField
          label={t("settings.keys.brave")}
          hint={t("settings.hints.brave")}
          configured={status?.brave_api_key ?? false}
          value={brave}
          onChange={setBrave}
          placeholder="BSA-…"
        />
        <ApiKeyField
          label={t("settings.keys.serper")}
          hint={t("settings.hints.serper")}
          configured={status?.serper_key ?? false}
          value={serper}
          onChange={setSerper}
          placeholder="serper-…"
        />
        <ApiKeyField
          label={t("settings.keys.tavily")}
          hint={t("settings.hints.tavily")}
          configured={status?.tavily_key ?? false}
          value={tavily}
          onChange={setTavily}
          placeholder="tvly-…"
        />
        <Button size="sm" onClick={save} disabled={saving}>
          {saving ? t("settings.saving") : saved ? t("settings.saved") : t("settings.saveKeys")}
        </Button>
      </CardContent>
    </Card>
  );
}
