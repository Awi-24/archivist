import { useEffect, useState } from "react";
import { CheckCircle } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { PageHeader } from "@/components/layout/PageHeader";
import { PageContainer } from "@/components/layout/PageContainer";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FormField } from "@/components/ui/form-field";
import { Input } from "@/components/ui/input";
import { EmbeddingsCard } from "@/components/settings/EmbeddingsCard";
import { LanguageCard } from "@/components/settings/LanguageCard";
import { LiteratureApisCard, type LiteratureApiStatus } from "@/components/settings/LiteratureApisCard";
import { SettingsSection } from "@/components/settings/SettingsSection";
import { ThemeCard } from "@/components/settings/ThemeCard";
import { TierCard } from "@/components/settings/TierCard";
import { useT } from "@/i18n";

type ProviderInfo = {
  tier: string;
  name: string;
  model: string;
  base_url?: string;
};

export function SettingsView() {
  const { t } = useT();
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
      .then((v) => {
        if (v) setEmailVal(v);
      })
      .catch(console.error);
    refreshLitStatus();
  }, []);

  const saveEmail = async () => {
    await invoke("cmd_set_setting", { key: "user.email", value: emailVal });
    setEmailSaved(true);
    setTimeout(() => setEmailSaved(false), 2000);
  };

  return (
    <>
      <PageHeader title={t("settings.title")} meta="// configuration" />
      <ScrollArea className="min-h-0 flex-1">
        <PageContainer className="view-transition stack-section" maxWidth="full">
          <SettingsSection title={t("settings.sectionGeneral")} columns={1}>
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <LanguageCard />
            </div>
            <ThemeCard />
            <Card>
              <CardHeader>
                <CardTitle>{t("settings.identification")}</CardTitle>
                <CardDescription>{t("settings.identificationDesc")}</CardDescription>
              </CardHeader>
              <CardContent className="flex flex-col gap-2 sm:flex-row">
                <FormField className="min-w-0 flex-1">
                  <Input
                    type="email"
                    value={emailVal}
                    onChange={(e) => setEmailVal(e.target.value)}
                    placeholder={t("settings.emailPlaceholder")}
                  />
                </FormField>
                <Button onClick={saveEmail} size="sm" className="self-end">
                  {emailSaved ? <CheckCircle className="h-4 w-4 text-success" /> : t("settings.save")}
                </Button>
              </CardContent>
            </Card>
          </SettingsSection>

          <SettingsSection title={t("settings.sectionLiterature")} description={t("settings.literatureDesc")} columns={1}>
            <LiteratureApisCard status={litStatus} onSaved={refreshLitStatus} />
          </SettingsSection>

          <SettingsSection title={t("settings.sectionEmbeddings")} columns={1}>
            <EmbeddingsCard />
          </SettingsSection>

          <SettingsSection title={t("settings.llmProviders")} columns={3}>
            {providers.length === 0 ? (
              <p className="font-mono text-sm text-muted-foreground sm:col-span-2 xl:col-span-3">{t("settings.loading")}</p>
            ) : (
              providers.map((p) => <TierCard key={p.tier} tier={p.tier} initial={p} />)
            )}
          </SettingsSection>
        </PageContainer>
      </ScrollArea>
    </>
  );
}
