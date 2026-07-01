import { invoke } from "@tauri-apps/api/core";
import { useSessionStore, type ReviewSession } from "@/stores/sessionStore";

export async function refreshProjectSessions(projectDir: string | null): Promise<ReviewSession[]> {
  if (!projectDir) {
    useSessionStore.getState().setSessions([]);
    return [];
  }
  const sessions = await invoke<ReviewSession[]>("list_sessions", { projectDir });
  useSessionStore.getState().setSessions(sessions);
  return sessions;
}
