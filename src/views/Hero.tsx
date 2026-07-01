import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { ArrowLeft, FolderOpen, Plus, Archive } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { useSessionStore, type ReviewSession } from "@/stores/sessionStore";

type Mode = "home" | "open" | "create";

function formatDate(iso: string) {
  try {
    return new Date(iso).toLocaleDateString("pt-BR", {
      day: "2-digit",
      month: "short",
      year: "numeric",
    });
  } catch {
    return "";
  }
}

export function Hero() {
  const navigate = useNavigate();
  const sessions = useSessionStore((s) => s.sessions);
  const setSessions = useSessionStore((s) => s.setSessions);

  const [mode, setMode] = useState<Mode>("home");
  const [name, setName] = useState("");
  const [projectDir, setProjectDir] = useState("");
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState("");

  const pickFolder = async () => {
    const selected = await open({ directory: true, multiple: false, title: "Selecionar pasta do projeto" });
    if (selected && typeof selected === "string") {
      try {
        await invoke("ensure_project_scaffold", { projectDir: selected });
        setProjectDir(selected);
        setError("");
      } catch (e) {
        setError(String(e));
      }
    }
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !projectDir.trim()) {
      setError("Preencha o nome e a pasta do projeto.");
      return;
    }
    setCreating(true);
    setError("");
    try {
      const review = await invoke<ReviewSession>("create_session", {
        name: name.trim(),
        projectDir: projectDir.trim(),
      });
      const updated = await invoke<ReviewSession[]>("list_sessions");
      setSessions(updated);
      navigate(`/chat/${review.id}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setCreating(false);
    }
  };

  const openSession = (id: string) => navigate(`/chat/${id}`);

  return (
    <div className="flex min-h-screen flex-col items-center justify-center gap-8 p-8">
      <div className="text-center">
        <div className="mb-3 flex justify-center">
          <Archive className="h-12 w-12 text-primary" />
        </div>
        <h1 className="text-4xl font-bold tracking-tight">Archivist</h1>
        <p className="mt-3 max-w-md text-muted-foreground">
          Bem-vindo! Conduza revisões sistemáticas PRISMA com um agente de IA que pesquisa,
          filtra e documenta a literatura por você.
        </p>
      </div>

      {mode === "home" && (
        <div className="flex w-full max-w-md flex-col gap-3 sm:flex-row">
          <Button
            size="lg"
            variant="outline"
            className="h-auto flex-1 flex-col gap-2 py-6"
            onClick={() => setMode("open")}
          >
            <FolderOpen className="h-6 w-6" />
            <span>Abrir projeto</span>
          </Button>
          <Button
            size="lg"
            className="h-auto flex-1 flex-col gap-2 py-6"
            onClick={() => setMode("create")}
          >
            <Plus className="h-6 w-6" />
            <span>Criar projeto</span>
          </Button>
        </div>
      )}

      {mode === "open" && (
        <Card className="w-full max-w-md">
          <CardHeader>
            <Button
              variant="ghost"
              size="sm"
              className="-ml-2 mb-1 w-fit gap-1 text-muted-foreground"
              onClick={() => setMode("home")}
            >
              <ArrowLeft className="h-4 w-4" />
              Voltar
            </Button>
            <CardTitle className="flex items-center gap-2">
              <FolderOpen className="h-5 w-5" />
              Abrir projeto
            </CardTitle>
            <CardDescription>Escolha uma revisão já criada para continuar</CardDescription>
          </CardHeader>
          <CardContent>
            {sessions.length === 0 ? (
              <div className="space-y-4 text-center">
                <p className="text-sm text-muted-foreground">
                  Nenhum projeto encontrado. Crie o primeiro para começar.
                </p>
                <Button className="w-full" onClick={() => setMode("create")}>
                  <Plus className="h-4 w-4" />
                  Criar projeto
                </Button>
              </div>
            ) : (
              <div className="flex flex-col gap-2">
                {sessions.map((s) => (
                  <Button
                    key={s.id}
                    variant="outline"
                    className="h-auto justify-start gap-3 px-4 py-3"
                    onClick={() => openSession(s.id)}
                  >
                    <FolderOpen className="h-4 w-4 shrink-0" />
                    <span className="flex min-w-0 flex-1 flex-col items-start gap-0.5">
                      <span className="truncate font-medium">{s.name}</span>
                      {s.updated_at && (
                        <span className="text-xs text-muted-foreground">
                          Atualizado em {formatDate(s.updated_at)}
                        </span>
                      )}
                    </span>
                  </Button>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}

      {mode === "create" && (
        <Card className="w-full max-w-md">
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
              Voltar
            </Button>
            <CardTitle className="flex items-center gap-2">
              <Plus className="h-5 w-5" />
              Criar projeto
            </CardTitle>
            <CardDescription>Configure uma nova revisão sistemática</CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={handleCreate} className="space-y-4">
              <div>
                <label className="mb-1 block text-sm font-medium">Nome da revisão</label>
                <Input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="ex: Mindfulness e ansiedade 2020-2024"
                  autoFocus
                />
              </div>
              <div>
                <label className="mb-1 block text-sm font-medium">Pasta do projeto</label>
                <div className="flex gap-2">
                  <Input
                    value={projectDir}
                    onChange={(e) => setProjectDir(e.target.value)}
                    placeholder="C:\Users\you\reviews\mindfulness"
                    className="flex-1"
                  />
                  <Button type="button" variant="outline" size="icon" onClick={pickFolder} title="Selecionar pasta">
                    <FolderOpen className="h-4 w-4" />
                  </Button>
                </div>
              </div>
              {error && <p className="text-sm text-destructive">{error}</p>}
              <Button type="submit" className="w-full" disabled={creating}>
                {creating ? "Criando…" : "Criar revisão"}
              </Button>
            </form>
          </CardContent>
        </Card>
      )}
    </div>
  );
}
