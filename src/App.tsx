import { useEffect } from "react";
import { BrowserRouter, Route, Routes } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { Hero } from "@/views/Hero";
import { ChatLayout } from "@/views/ChatLayout";
import { SettingsView } from "@/views/Settings";
import { useSessionStore, type ReviewSession } from "@/stores/sessionStore";

export default function App() {
  const setSessions = useSessionStore((s) => s.setSessions);

  useEffect(() => {
    invoke<ReviewSession[]>("list_sessions")
      .then(setSessions)
      .catch(console.error);
  }, [setSessions]);

  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Hero />} />
        <Route path="/chat/:id" element={<ChatLayout />} />
        <Route path="/settings" element={<SettingsView />} />
      </Routes>
    </BrowserRouter>
  );
}
