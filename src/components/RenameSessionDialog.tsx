import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useT } from "@/i18n";
import { refreshProjectSessions } from "@/lib/sessions";
import { useProjectStore } from "@/stores/projectStore";

export function RenameSessionDialog({
  open,
  onOpenChange,
  sessionId,
  currentName,
  onRenamed,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  sessionId: string;
  currentName: string;
  onRenamed: (name: string) => void;
}) {
  const { t } = useT();
  const currentProjectDir = useProjectStore((s) => s.currentProjectDir);
  const [name, setName] = useState(currentName);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (open) setName(currentName);
  }, [open, currentName]);

  if (!open) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!trimmed || saving) return;
    setSaving(true);
    try {
      await invoke("rename_session", { id: sessionId, name: trimmed });
      if (currentProjectDir) await refreshProjectSessions(currentProjectDir);
      onRenamed(trimmed);
      onOpenChange(false);
    } catch (err) {
      console.error(err);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-[var(--z-modal)] flex items-center justify-center bg-background/80 p-4">
      <form
        onSubmit={(e) => void handleSubmit(e)}
        className="w-full max-w-sm rounded-md border border-border bg-paper p-4 shadow-lg"
      >
        <h2 className="mb-3 font-serif text-lg font-semibold">{t("sidebar.rename")}</h2>
        <Input value={name} onChange={(e) => setName(e.target.value)} autoFocus className="mb-4" />
        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" size="sm" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
          <Button type="submit" size="sm" disabled={saving || !name.trim()}>
            {t("common.save")}
          </Button>
        </div>
      </form>
    </div>
  );
}
