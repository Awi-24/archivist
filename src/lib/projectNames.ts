/** Strip characters invalid in Windows folder names (mirrors backend). */
export function sanitizeFolderName(name: string): string {
  let out = name.trim().replace(/[<>:"/\\|?*]/g, "_");
  while (out.endsWith(".") || out.endsWith(" ")) {
    out = out.slice(0, -1);
  }
  return out;
}

export function projectBasename(projectDir: string): string {
  const parts = projectDir.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] ?? "project";
}

/** Default chat label: `{folder}-{n}` (e.g. mindfulness-1, mindfulness-2). */
export function defaultChatName(projectDir: string, existingCount: number): string {
  const base = projectBasename(projectDir);
  return `${base}-${existingCount + 1}`;
}

export function defaultChatNameForNewProject(projectName: string): string {
  const base = sanitizeFolderName(projectName) || "project";
  return `${base}-1`;
}

export function parentDirOf(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, "");
  const idx = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  if (idx <= 0) return trimmed;
  return trimmed.slice(0, idx);
}

export function joinPath(parent: string, child: string): string {
  const sep = parent.includes("\\") ? "\\" : "/";
  return `${parent.replace(/[\\/]+$/, "")}${sep}${child}`;
}
