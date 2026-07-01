import { useEffect, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { ArrowLeft, FolderOpen, Plus } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FormField } from "@/components/ui/form-field";
import { Input } from "@/components/ui/input";
import { refreshProjectSessions } from "@/lib/sessions";
import {
  defaultChatNameForNewProject,
  joinPath,
  parentDirOf,
  sanitizeFolderName,
} from "@/lib/projectNames";
import { useProjectStore } from "@/stores/projectStore";
import type { ReviewSession } from "@/stores/sessionStore";
import { useT } from "@/i18n";
import logo from "@/assets/logo.png";

type Mode = "home" | "create";

export function Hero() {
  const { t } = useT();
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const currentProjectDir = useProjectStore((s) => s.currentProjectDir);
  const openProjectFolder = useProjectStore((s) => s.openProjectFolder);
  const setCurrentProjectDir = useProjectStore((s) => s.setCurrentProjectDir);

  const [mode, setMode] = useState<Mode>("home");
  const [projectName, setProjectName] = useState("");
  const [parentPath, setParentPath] = useState("");
  const [chatName, setChatName] = useState("");
  const [chatNameEdited, setChatNameEdited] = useState(false);
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (searchParams.get("new") === "1" && currentProjectDir) {
      setMode("create");
      setParentPath(parentDirOf(currentProjectDir));
      setSearchParams({}, { replace: true });
    }
  }, [searchParams, currentProjectDir, setSearchParams]);

  useEffect(() => {
    if (!chatNameEdited && projectName.trim()) {
      setChatName(defaultChatNameForNewProject(projectName));
    }
  }, [projectName, chatNameEdited]);

  const pickParentFolder = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("hero.pickParentDialog"),
    });
    if (selected && typeof selected === "string") {
      try {
        const normalized = await invoke<string>("normalize_project_path", { path: selected });
        setParentPath(normalized);
        setError("");
      } catch (e) {
        setError(String(e));
      }
    }
  };

  const handleOpenProject = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("hero.pickProjectDialog"),
    });
    if (!selected || typeof selected !== "string") return;
    try {
      const normalized = await openProjectFolder(selected);
      const sessions = await refreshProjectSessions(normalized);
      if (sessions.length === 1) {
        navigate(`/chat/${sessions[0].id}`);
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    const parent = parentPath.trim();
    const folder = projectName.trim();
    if (!folder || !parent) {
      setError(t("hero.fillFields"));
      return;
    }
    setCreating(true);
    setError("");
    try {
      const projectPath = await invoke<string>("create_project", {
        parentDir: parent,
        projectName: folder,
      });
      await setCurrentProjectDir(projectPath);
      const sessionLabel =
        chatName.trim() || defaultChatNameForNewProject(sanitizeFolderName(folder));
      const review = await invoke<ReviewSession>("create_session", {
        name: sessionLabel,
        projectDir: projectPath,
        parentReviewId: null,
        focusNote: null,
      });
      await refreshProjectSessions(projectPath);
      navigate(`/chat/${review.id}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  };

  const startCreate = () => {
    setMode("create");
    setProjectName("");
    setParentPath("");
    setChatName("");
    setChatNameEdited(false);
    setError("");
  };

  const safeFolder = sanitizeFolderName(projectName);
  const previewPath =
    parentPath.trim() && safeFolder ? joinPath(parentPath.trim(), safeFolder) : "";

  return (
    <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-6 overflow-auto p-[var(--spacing-page)] sm:gap-8">
      <div className="view-transition w-full max-w-md text-center">
        <div className="mb-3 flex justify-center">
          <img
            src={logo}
            alt="Archivist"
            className="h-16 w-16 object-contain rounded-md border border-border bg-paper p-1 shadow-[var(--shadow-brutal)] sm:h-20 sm:w-20"
          />
        </div>
        <h1 className="font-serif text-2xl font-bold tracking-tight sm:text-4xl">Archivist</h1>
        <p className="mx-auto mt-3 max-w-md font-mono text-xs text-muted-foreground sm:text-sm">{t("hero.subtitle")}</p>
      </div>

      {error && mode === "home" && (
        <p className="max-w-md text-center font-mono text-sm text-destructive">{error}</p>
      )}

      {mode === "home" && (
        <div className="view-transition flex w-full max-w-md flex-col gap-3 sm:flex-row">
          <Button
            size="lg"
            variant="outline"
            className="h-auto flex-1 flex-col gap-2 py-6"
            onClick={handleOpenProject}
          >
            <FolderOpen className="h-6 w-6" />
            <span>{t("hero.openProject")}</span>
          </Button>
          <Button size="lg" className="h-auto flex-1 flex-col gap-2 py-6" onClick={startCreate}>
            <Plus className="h-6 w-6" />
            <span>{t("hero.createProject")}</span>
          </Button>
        </div>
      )}

      {mode === "create" && (
        <Card className="view-transition w-full max-w-md">
          <CardHeader>
            <Button
              variant="ghost"
              size="sm"
              className="-ml-2 mb-1 w-fit gap-1 text-muted-foreground"
              onClick={() => {
                setMode("home");
                setError("");
              }}
            >
              <ArrowLeft className="h-4 w-4" />
              {t("nav.back")}
            </Button>
            <CardTitle className="flex items-center gap-2">
              <Plus className="h-5 w-5" />
              {t("hero.createTitle")}
            </CardTitle>
            <CardDescription>{t("hero.createDesc")}</CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={handleCreate} className="stack-section">
              <FormField label={t("hero.projectName")}>
                <Input
                  value={projectName}
                  onChange={(e) => setProjectName(e.target.value)}
                  placeholder={t("hero.projectNamePlaceholder")}
                  autoFocus
                />
              </FormField>
              <FormField label={t("hero.parentPath")} hint={t("hero.parentPathHint")}>
                <div className="flex gap-2">
                  <Input
                    value={parentPath}
                    onChange={(e) => setParentPath(e.target.value)}
                    placeholder={t("hero.parentPathPlaceholder")}
                    className="flex-1"
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="icon"
                    onClick={pickParentFolder}
                    title={t("hero.pickParent")}
                  >
                    <FolderOpen className="h-4 w-4" />
                  </Button>
                </div>
              </FormField>
              {previewPath && (
                <p className="font-mono text-[10px] text-muted-foreground">
                  {t("hero.projectPathPreview", { path: previewPath })}
                </p>
              )}
              <FormField label={t("hero.chatName")} hint={t("hero.chatNameHint")}>
                <Input
                  value={chatName}
                  onChange={(e) => {
                    setChatNameEdited(true);
                    setChatName(e.target.value);
                  }}
                  placeholder={t("hero.chatNamePlaceholder")}
                />
              </FormField>
              {error && <p className="font-mono text-sm text-destructive">{error}</p>}
              <Button type="submit" className="w-full" disabled={creating}>
                {creating ? t("hero.creating") : t("hero.createReview")}
              </Button>
            </form>
          </CardContent>
        </Card>
      )}
    </div>
  );
}
