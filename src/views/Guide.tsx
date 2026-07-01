import { useEffect, useState } from "react";

import { openUrl } from "@tauri-apps/plugin-opener";

import { getVersion } from "@tauri-apps/api/app";

import { ExternalLink } from "lucide-react";

import { PageHeader } from "@/components/layout/PageHeader";

import { PageContainer } from "@/components/layout/PageContainer";

import { PaperPanel } from "@/components/layout/PaperPanel";

import { ScrollArea } from "@/components/ui/scroll-area";

import { Button } from "@/components/ui/button";

import { MarkdownContent } from "@/components/MarkdownContent";

import { useT } from "@/i18n";

import guideEn from "@/content/guide.en.md?raw";

import guidePt from "@/content/guide.pt.md?raw";



export function Guide() {

  const { t, locale } = useT();

  const [version, setVersion] = useState("0.1.0-alpha.1");



  useEffect(() => {

    getVersion()

      .then(setVersion)

      .catch(() => setVersion("0.1.0-alpha.1"));

  }, []);



  const content = locale === "pt" ? guidePt : guideEn;



  const openLink = (url: string) => {

    openUrl(url).catch(() => window.open(url, "_blank"));

  };



  return (

    <>

      <PageHeader title={t("guide.title")} meta="// documentation" />

      <ScrollArea className="min-h-0 flex-1">

        <PageContainer>

          <PaperPanel noShadow className="p-[var(--spacing-section)] view-transition">

            <MarkdownContent content={content} />

          </PaperPanel>



          <div className="paper-surface rounded-md p-[var(--spacing-section)] font-mono text-sm">

            <p className="meta-kv">

              {t("guide.version")} = {version}

            </p>

            <p className="meta-kv mt-2">

              {t("guide.author")} ={" "}

              <button

                type="button"

                className="text-foreground underline"

                onClick={() => openLink("https://github.com/Awi-24")}

              >

                Awi-24

              </button>

            </p>

            <p className="meta-kv mt-2">{t("guide.repo")} = archivist</p>

            <div className="mt-4 flex flex-wrap gap-2">

              <Button variant="outline" size="sm" onClick={() => openLink("https://github.com/Awi-24/archivist")}>

                <ExternalLink className="h-4 w-4" />

                github.com/Awi-24/archivist

                <ExternalLink className="h-3 w-3 opacity-60" />

              </Button>

            </div>

          </div>

        </PageContainer>

      </ScrollArea>

    </>

  );

}

