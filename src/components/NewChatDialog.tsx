import { useEffect, useState } from "react";
import { X } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FormField } from "@/components/ui/form-field";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { defaultChatName } from "@/lib/projectNames";
import { refreshProjectSessions } from "@/lib/sessions";
import { useProjectStore } from "@/stores/projectStore";
import { useSessionStore, type ReviewSession } from "@/stores/sessionStore";
import { useT } from "@/i18n";

type NewChatDialogProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated?: (id: string) => void;
};

export function NewChatDialog({ open, onOpenChange, onCreated }: NewChatDialogProps) {
  const { t } = useT();
  const currentProjectDir = useProjectStore((s) => s.currentProjectDir);
  const sessions = useSessionStore((s) => s.sessions);
  const [name, setName] = useState("");
  const [parentId, setParentId] = useState<string>("none");
  const [focusNote, setFocusNote] = useState("");
  const [creating, setCreating] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!open || !currentProjectDir) return;
    setName(defaultChatName(currentProjectDir, sessions.length));
  }, [open, currentProjectDir, sessions.length]);

  if (!open) return null;

  const reset = () => {
    setName("");
    setParentId("none");
    setFocusNote("");
    setError("");
  };

  const close = () => {
    reset();
    onOpenChange(false);
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!currentProjectDir || !name.trim()) {
      setError(t("newChat.fillName"));
      return;
    }
    setCreating(true);
    setError("");
    try {
      const review = await invoke<ReviewSession>("create_session", {
        name: name.trim(),
        projectDir: currentProjectDir,
        parentReviewId: parentId === "none" ? null : parentId,
        focusNote: focusNote.trim() || null,
      });
      await refreshProjectSessions(currentProjectDir);
      reset();
      onOpenChange(false);
      onCreated?.(review.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setCreating(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-[calc(var(--z-dropdown)+10)] flex items-center justify-center bg-foreground/25 p-4 backdrop-blur-[1px]"
      onClick={close}
    >
      <Card className="w-full max-w-md shadow-lg" onClick={(e) => e.stopPropagation()}>
        <CardHeader className="flex flex-row items-start justify-between gap-2">
          <div>
            <CardTitle>{t("newChat.title")}</CardTitle>
            <CardDescription>{t("newChat.desc")}</CardDescription>
          </div>
          <Button type="button" variant="ghost" size="icon" className="h-8 w-8 shrink-0" onClick={close}>
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent>
          <form onSubmit={handleCreate} className="stack-section">
            <FormField label={t("newChat.name")} hint={t("newChat.nameHint")}>
              <Input
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={t("newChat.namePlaceholder")}
                autoFocus
              />
            </FormField>

            {sessions.length > 0 && (
              <FormField label={t("newChat.inheritFrom")} hint={t("newChat.inheritHint")}>
                <Select value={parentId} onValueChange={setParentId}>
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="none">{t("newChat.inheritNone")}</SelectItem>
                    {sessions.map((s) => (
                      <SelectItem key={s.id} value={s.id}>
                        {s.name}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </FormField>
            )}

            <FormField label={t("newChat.focus")} hint={t("newChat.focusHint")}>
              <Textarea
                value={focusNote}
                onChange={(e) => setFocusNote(e.target.value)}
                placeholder={t("newChat.focusPlaceholder")}
                rows={3}
                className="resize-none"
              />
            </FormField>

            {error && <p className="font-mono text-sm text-destructive">{error}</p>}

            <div className="flex justify-end gap-2">
              <Button type="button" variant="outline" onClick={close}>
                {t("common.cancel")}
              </Button>
              <Button type="submit" disabled={creating}>
                {creating ? t("newChat.creating") : t("newChat.create")}
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}
