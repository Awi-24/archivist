import { useParams } from "react-router-dom";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { PanelRight } from "lucide-react";
import { PaperPanel } from "@/components/layout/PaperPanel";
import { PageHeader } from "@/components/layout/PageHeader";
import { RightSidePanel } from "@/components/layout/RightSidePanel";
import { ChatThread } from "@/components/ChatThread";
import { ChatInput } from "@/components/ChatInput";
import { Button } from "@/components/ui/button";
import { refreshProjectSessions } from "@/lib/sessions";
import { useIsNarrow } from "@/hooks/useBreakpoint";
import { useLayoutStore } from "@/stores/layoutStore";
import { useProjectStore } from "@/stores/projectStore";
import { useSessionStore, type ReviewSession } from "@/stores/sessionStore";
import { useChatStore } from "@/stores/chatStore";
import { usePipelineLogStore } from "@/stores/pipelineLogStore";
import { useT } from "@/i18n";
import type { RawMessage } from "@/lib/messages";

export function ChatLayout() {
  const { t } = useT();
  const { id } = useParams<{ id: string }>();
  const isNarrow = useIsNarrow();
  const projectPanelOpen = useLayoutStore((s) => s.projectPanelOpen);
  const toggleProjectPanel = useLayoutStore((s) => s.toggleProjectPanel);
  const setActiveId = useSessionStore((s) => s.setActiveId);
  const sessions = useSessionStore((s) => s.sessions);
  const currentProjectDir = useProjectStore((s) => s.currentProjectDir);
  const setCurrentProjectDir = useProjectStore((s) => s.setCurrentProjectDir);
  const setMessages = useChatStore((s) => s.setMessages);
  const clearLogs = usePipelineLogStore((s) => s.clear);
  const [sessionName, setSessionName] = useState<string>("");

  useEffect(() => {
    if (!id) return;
    setActiveId(id);
    setSessionName("");
    clearLogs();
    const activeStream = useChatStore.getState().streaming;
    if (!activeStream || activeStream.review_id !== id) {
      useChatStore.setState({ streaming: null });
    }
    invoke<RawMessage[]>("cmd_list_messages", { reviewId: id })
      .then((raw) => setMessages(raw))
      .catch(console.error);
    invoke<ReviewSession | null>("get_session", { id })
      .then(async (s) => {
        if (!s) return;
        setSessionName(s.name);
        await setCurrentProjectDir(s.project_dir);
        await refreshProjectSessions(s.project_dir);
      })
      .catch(console.error);
  }, [id, setActiveId, setMessages, setCurrentProjectDir, clearLogs]);

  const name = sessionName || sessions.find((s) => s.id === id)?.name || id?.slice(0, 8);
  const showPanel = projectPanelOpen && !isNarrow && id && currentProjectDir;

  return (
    <div className="flex min-h-0 min-w-0 flex-1 gap-1 p-1 sm:gap-2 sm:p-2">
      <PaperPanel className="flex h-full min-h-0 min-w-0 flex-1 flex-col rounded-md">
        <PageHeader
          title={name ?? ""}
          meta={id ? `// review_id = ${id.slice(0, 8)}…` : undefined}
          showBack={false}
          compact
          actions={
            <Button
              variant="ghost"
              size="icon"
              className="h-8 w-8"
              onClick={toggleProjectPanel}
              title={t("panel.toggle")}
            >
              <PanelRight className="h-4 w-4" />
            </Button>
          }
        />
        <ChatThread />
        <ChatInput />
      </PaperPanel>
      {showPanel && <RightSidePanel reviewId={id} projectDir={currentProjectDir} />}
    </div>
  );
}
