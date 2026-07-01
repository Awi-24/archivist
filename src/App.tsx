import { useEffect } from "react";
import { BrowserRouter, Route, Routes } from "react-router-dom";
import { Hero } from "@/views/Hero";
import { ChatLayout } from "@/views/ChatLayout";
import { PairReviewWindow } from "@/views/PairReviewWindow";
import { SettingsView } from "@/views/Settings";
import { Guide } from "@/views/Guide";
import { MainLayout } from "@/components/layout/MainLayout";
import { refreshProjectSessions } from "@/lib/sessions";
import { useLocaleStore } from "@/i18n";
import { useProjectStore } from "@/stores/projectStore";
import { useThemeStore } from "@/stores/themeStore";

export default function App() {
  const initLocale = useLocaleStore((s) => s.init);
  const localeReady = useLocaleStore((s) => s.ready);
  const initTheme = useThemeStore((s) => s.init);
  const themeReady = useThemeStore((s) => s.ready);
  const initProject = useProjectStore((s) => s.init);
  const projectReady = useProjectStore((s) => s.ready);
  const currentProjectDir = useProjectStore((s) => s.currentProjectDir);

  useEffect(() => {
    void initLocale();
    void initTheme();
    void initProject();
  }, [initLocale, initTheme, initProject]);

  useEffect(() => {
    if (!localeReady || !projectReady) return;
    void refreshProjectSessions(currentProjectDir).catch(console.error);
  }, [localeReady, projectReady, currentProjectDir]);

  if (!localeReady || !themeReady || !projectReady) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-background font-mono text-sm text-muted-foreground">
        Loading…
      </div>
    );
  }

  return (
    <BrowserRouter>
      <Routes>
        <Route path="/pair-review/:id" element={<PairReviewWindow />} />
        <Route element={<MainLayout />}>
          <Route path="/" element={<Hero />} />
          <Route path="/chat/:id" element={<ChatLayout />} />
          <Route path="/settings" element={<SettingsView />} />
          <Route path="/guide" element={<Guide />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}
