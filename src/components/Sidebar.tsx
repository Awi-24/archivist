import { useEffect, useState } from "react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { BookOpen, FolderOpen, Plus, Settings, Trash2 } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { RenameSessionDialog } from "@/components/RenameSessionDialog";
import { useIsNarrow } from "@/hooks/useBreakpoint";
import { refreshProjectSessions } from "@/lib/sessions";
import { useChatStore } from "@/stores/chatStore";
import { useLayoutStore } from "@/stores/layoutStore";
import { usePipelineLogStore } from "@/stores/pipelineLogStore";
import { emptyFunnel, useProjectPanelStore } from "@/stores/projectPanelStore";
import { useProjectStore } from "@/stores/projectStore";
import { useSessionStore } from "@/stores/sessionStore";
import { useT } from "@/i18n";
import { cn } from "@/lib/utils";
import { NewChatDialog } from "@/components/NewChatDialog";

function projectFolderLabel(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

export function Sidebar() {
  const { t } = useT();
  const navigate = useNavigate();
  const location = useLocation();
  const isNarrow = useIsNarrow();
  const sidebarOpen = useLayoutStore((s) => s.sidebarOpen);
  const setSidebarOpen = useLayoutStore((s) => s.setSidebarOpen);
  const sessions = useSessionStore((s) => s.sessions);
  const activeId = useSessionStore((s) => s.activeId);
  const currentProjectDir = useProjectStore((s) => s.currentProjectDir);
  const openProjectFolder = useProjectStore((s) => s.openProjectFolder);
  const [newChatOpen, setNewChatOpen] = useState(false);
  const [renameTarget, setRenameTarget] = useState<{ id: string; name: string } | null>(null);

  useEffect(() => {
    if (isNarrow) setSidebarOpen(false);
  }, [location.pathname, isNarrow, setSidebarOpen]);

  const switchProject = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("hero.pickFolderDialog"),
    });
    if (selected && typeof selected === "string") {
      const normalized = await openProjectFolder(selected);
      await refreshProjectSessions(normalized);
      navigate("/");
      if (isNarrow) setSidebarOpen(false);
    }
  };

  const clearProject = async () => {
    if (!currentProjectDir) return;
    const label = projectFolderLabel(currentProjectDir);
    if (!confirm(t("sidebar.clearProjectConfirm", { name: label }))) return;
    try {
      await invoke("clear_project", { projectDir: currentProjectDir });
      useSessionStore.getState().setActiveId(null);
      useChatStore.getState().setMessages([]);
      useChatStore.setState({ streaming: null });
      usePipelineLogStore.getState().clear();
      useProjectPanelStore.setState({
        funnel: emptyFunnel(),
        papers: [],
        files: [],
        reviewId: null,
      });
      await refreshProjectSessions(currentProjectDir);
      navigate("/");
      if (isNarrow) setSidebarOpen(false);
    } catch (e) {
      console.error("clear_project failed", e);
    }
  };

  return (
    <aside
      className={cn(
        "flex flex-col border-r border-border bg-muted/50",
        isNarrow
          ? cn(
              "fixed bottom-0 left-0 top-9 z-[var(--z-sidebar)] w-[var(--sidebar-width)] shadow-lg transition-transform duration-[var(--duration-normal)] ease-[var(--ease-out)]",
              sidebarOpen ? "translate-x-0" : "-translate-x-full pointer-events-none",
            )
          : "relative w-[var(--sidebar-width)] shrink-0",
      )}
    >
      <div className="stack-field border-b border-border p-2 md:p-3">
        {currentProjectDir ? (
          <div className="stack-field">
            <p className="terminal-label">{t("sidebar.project")}</p>
            <p className="truncate font-mono text-xs" title={currentProjectDir}>
              {projectFolderLabel(currentProjectDir)}
            </p>
            <Button variant="ghost" size="sm" className="h-7 w-full justify-start px-2 text-xs" onClick={switchProject}>
              <FolderOpen className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate">{t("sidebar.changeProject")}</span>
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="h-7 w-full justify-start px-2 text-xs text-destructive hover:text-destructive"
              onClick={() => void clearProject()}
            >
              <Trash2 className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate">{t("sidebar.clearProject")}</span>
            </Button>
          </div>
        ) : (
          <Button variant="outline" size="sm" className="w-full" onClick={switchProject}>
            <FolderOpen className="h-4 w-4 shrink-0" />
            <span className="truncate">{t("hero.openProject")}</span>
          </Button>
        )}
        <Button
          variant="outline"
          size="sm"
          className="w-full"
          disabled={!currentProjectDir}
          onClick={() => setNewChatOpen(true)}
        >
          <Plus className="h-4 w-4 shrink-0" />
          <span className="truncate">{t("nav.newChat")}</span>
        </Button>
      </div>

      <NewChatDialog
        open={newChatOpen}
        onOpenChange={setNewChatOpen}
        onCreated={(id) => {
          if (isNarrow) setSidebarOpen(false);
          navigate(`/chat/${id}`);
        }}
      />

      {renameTarget && (
        <RenameSessionDialog
          open={!!renameTarget}
          onOpenChange={(open) => !open && setRenameTarget(null)}
          sessionId={renameTarget.id}
          currentName={renameTarget.name}
          onRenamed={() => setRenameTarget(null)}
        />
      )}

      <ScrollArea className="min-h-0 flex-1">
        <nav className="p-1.5 md:p-2">
          {!currentProjectDir ? (
            <p className="p-2 font-mono text-xs text-muted-foreground">{t("sidebar.noProject")}</p>
          ) : sessions.length === 0 ? (
            <p className="p-2 font-mono text-xs text-muted-foreground">{t("sidebar.noSessions")}</p>
          ) : (
            sessions.map((s) => (
              <ContextMenu key={s.id}>
                <ContextMenuTrigger asChild>
                  <div className="group relative mb-1" data-allow-context-menu>
                    <Link
                      to={`/chat/${s.id}`}
                      onClick={() => isNarrow && setSidebarOpen(false)}
                      className={cn(
                        "session-nav-link block rounded-md border border-transparent px-2 py-2 font-mono text-xs transition-colors duration-[var(--duration-fast)] hover:bg-accent md:px-3 md:text-sm",
                        s.id === activeId && "session-nav-link--active bg-accent font-medium",
                      )}
                    >
                      <span className="line-clamp-2 break-words">{s.name}</span>
                    </Link>
                  </div>
                </ContextMenuTrigger>
                <ContextMenuContent>
                  <ContextMenuItem onSelect={() => setRenameTarget({ id: s.id, name: s.name })}>
                    {t("sidebar.rename")}
                  </ContextMenuItem>
                  <ContextMenuItem
                    variant="destructive"
                    onSelect={() => {
                      if (confirm(t("sidebar.deleteConfirm", { name: s.name }))) {
                        void invoke("delete_session", { id: s.id }).then(async () => {
                          await refreshProjectSessions(currentProjectDir);
                          if (activeId === s.id) {
                            useSessionStore.getState().setActiveId(null);
                            navigate("/");
                          }
                        });
                      }
                    }}
                  >
                    {t("sidebar.delete")}
                  </ContextMenuItem>
                </ContextMenuContent>
              </ContextMenu>
            ))
          )}
        </nav>
      </ScrollArea>

      <Separator />
      <div className="stack-field p-2 md:p-3">
        <Link to="/guide" onClick={() => isNarrow && setSidebarOpen(false)}>
          <Button
            variant={location.pathname === "/guide" ? "secondary" : "ghost"}
            size="sm"
            className="w-full justify-start"
          >
            <BookOpen className="h-4 w-4 shrink-0" />
            <span className="truncate">{t("nav.guide")}</span>
          </Button>
        </Link>
        <Link to="/settings" onClick={() => isNarrow && setSidebarOpen(false)}>
          <Button
            variant={location.pathname === "/settings" ? "secondary" : "ghost"}
            size="sm"
            className="w-full justify-start"
          >
            <Settings className="h-4 w-4 shrink-0" />
            <span className="truncate">{t("nav.settings")}</span>
          </Button>
        </Link>
      </div>
    </aside>
  );
}
