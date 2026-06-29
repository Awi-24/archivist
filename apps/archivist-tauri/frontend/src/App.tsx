import { useEffect } from "react";
import { HashRouter, Navigate, Route, Routes } from "react-router-dom";
import { listen } from "@tauri-apps/api/event";
import * as api from "./api";
import { Sidebar } from "./components/Sidebar";
import { Chat } from "./views/Chat";
import { Documents } from "./views/Documents";
import { Export } from "./views/Export";
import { ManualScreen } from "./views/ManualScreen";
import { ReviewList } from "./views/ReviewList";
import { Screening } from "./views/Screening";
import { Search } from "./views/Search";
import { Settings } from "./views/Settings";
import { useReviewStore } from "./stores/reviewStore";
import { useSettingsStore } from "./stores/settingsStore";

function AppShell() {
  const review = useReviewStore(s => s.activeReview);

  return (
    <div className="flex h-full">
      <Sidebar />
      <main className="flex-1 overflow-hidden flex flex-col bg-bg">
        <div className="border-b border-ink px-4 py-2 flex items-center gap-4 shrink-0">
          <span className="font-bold text-xs tracking-widest">ARCHIVIST</span>
          {review && (
            <>
              <span className="text-muted text-xs">·</span>
              <span className="text-xs font-mono text-muted truncate">{review.title}</span>
            </>
          )}
        </div>
        <div className="flex-1 overflow-hidden">
          <Routes>
            <Route path="/" element={<Navigate to="/screen" replace />} />
            <Route path="/chat"     element={<Chat />} />
            <Route path="/search"   element={<Search />} />
            <Route path="/screen"   element={<Screening />} />
            <Route path="/manual"   element={<ManualScreen />} />
            <Route path="/docs"     element={<Documents />} />
            <Route path="/export"   element={<Export />} />
            <Route path="/settings" element={<Settings />} />
          </Routes>
        </div>
      </main>
    </div>
  );
}

export default function App() {
  const { setReviews, setActiveReview } = useReviewStore();
  const { setSettings } = useSettingsStore();

  async function boot() {
    try {
      const s = await api.getSettings();
      setSettings(s);
      if (s.project_dir) {
        await api.setProjectDir(s.project_dir);
        const reviews = await api.listReviews();
        setReviews(reviews);
        if (reviews.length > 0) setActiveReview(reviews[0]);
      }
    } catch {
      // No project dir yet — user goes to Settings
    }
  }

  useEffect(() => {
    boot();
    const unsub = listen("db-changed", () => boot());
    return () => { unsub.then(fn => fn()); };
  }, []);

  return (
    <HashRouter>
      <Routes>
        <Route path="/reviews" element={<ReviewList />} />
        <Route path="/*" element={<AppShell />} />
      </Routes>
    </HashRouter>
  );
}
