import { cn } from "@/lib/utils";

export function AppShell({ className, children }: { className?: string; children: React.ReactNode }) {
  return (
    <div className={cn("flex h-screen overflow-hidden bg-background", className)}>{children}</div>
  );
}
