import { Link, Outlet, useParams } from "react-router-dom";
import { Settings } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Sidebar } from "@/components/Sidebar";
import { ChatThread } from "@/components/ChatThread";
import { ChatInput } from "@/components/ChatInput";
import { useSessionStore, type ReviewSession } from "@/stores/sessionStore";
import { useChatStore } from "@/stores/chatStore";
import { useEffect, useState } from "react";
import type { Message } from "@/types/messages";

export function ChatLayout() {
  const { id } = useParams<{ id: string }>();
  const setActiveId = useSessionStore((s) => s.setActiveId);
  const sessions = useSessionStore((s) => s.sessions);
  const setMessages = useChatStore((s) => s.setMessages);
  const [sessionName, setSessionName] = useState<string>("");

  useEffect(() => {
    if (!id) return;
    setActiveId(id);
    invoke<Message[]>("cmd_list_messages", { reviewId: id })
      .then(setMessages)
      .catch(console.error);
    // Try to get session name
    invoke<ReviewSession | null>("get_session", { id })
      .then((s) => { if (s) setSessionName(s.name); })
      .catch(console.error);
  }, [id, setActiveId, setMessages]);

  // Also look up from already-loaded sessions list
  const name = sessionName || sessions.find((s) => s.id === id)?.name || id?.slice(0, 8);

  return (
    <div className="flex h-screen">
      <Sidebar />
      <main className="flex flex-1 flex-col overflow-hidden">
        <header className="flex shrink-0 items-center justify-between border-b px-4 py-2">
          <h2 className="truncate text-sm font-medium" title={name}>
            {name}
          </h2>
          <Link to="/settings" className="shrink-0">
            <Button variant="ghost" size="sm">
              <Settings className="h-4 w-4" />
              Configurações
            </Button>
          </Link>
        </header>
        <ChatThread />
        <ChatInput />
        <Outlet />
      </main>
    </div>
  );
}
