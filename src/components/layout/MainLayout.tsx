import { Outlet } from "react-router-dom";
import { useEffect } from "react";
import { TitleBar } from "@/components/layout/TitleBar";
import { Sidebar } from "@/components/Sidebar";
import { useIsNarrow } from "@/hooks/useBreakpoint";
import { useLayoutStore } from "@/stores/layoutStore";

export function MainLayout() {
  const isNarrow = useIsNarrow();
  const sidebarOpen = useLayoutStore((s) => s.sidebarOpen);
  const setSidebarOpen = useLayoutStore((s) => s.setSidebarOpen);

  useEffect(() => {
    if (!isNarrow) setSidebarOpen(false);
  }, [isNarrow, setSidebarOpen]);

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-background">
      <TitleBar />
      <div className="relative flex min-h-0 min-w-0 flex-1">
        {isNarrow && sidebarOpen && (
          <button
            type="button"
            className="fixed inset-0 top-9 z-[calc(var(--z-sidebar)-1)] bg-foreground/20 backdrop-blur-[1px]"
            onClick={() => setSidebarOpen(false)}
            aria-label="Close menu"
          />
        )}
        <Sidebar />
        <main className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
