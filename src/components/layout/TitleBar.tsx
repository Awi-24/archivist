import { useEffect, useState } from "react";
import { PanelLeft } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import logo from "@/assets/logo.png";
import { Button } from "@/components/ui/button";
import { useIsNarrow } from "@/hooks/useBreakpoint";
import { useLayoutStore } from "@/stores/layoutStore";
import { cn } from "@/lib/utils";

function TrafficButton({
  color,
  label,
  onClick,
}: {
  color: "close" | "minimize" | "maximize";
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className={cn(
        "h-3 w-3 shrink-0 rounded-full border border-black/10 transition-opacity hover:opacity-90",
        color === "close" && "bg-[var(--chrome-close)]",
        color === "minimize" && "bg-[var(--chrome-minimize)]",
        color === "maximize" && "bg-[var(--chrome-maximize)]",
      )}
    />
  );
}

export function TitleBar() {
  const [maximized, setMaximized] = useState(false);
  const isNarrow = useIsNarrow();
  const toggleSidebar = useLayoutStore((s) => s.toggleSidebar);

  useEffect(() => {
    const win = getCurrentWindow();
    void win.isMaximized().then(setMaximized);
    const unlisten = win.onResized(() => {
      void win.isMaximized().then(setMaximized);
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  const win = getCurrentWindow();

  return (
    <header className="flex h-9 shrink-0 items-center border-b border-border bg-paper">
      <div
        data-tauri-drag-region
        className="flex min-w-0 flex-1 items-center gap-1 px-2 sm:gap-2 sm:px-3"
      >
        {isNarrow && (
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="h-7 w-7 shrink-0"
            onClick={toggleSidebar}
            aria-label="Toggle menu"
          >
            <PanelLeft className="h-4 w-4" />
          </Button>
        )}
        <img src={logo} alt="" className="h-5 w-5 shrink-0 object-contain" data-tauri-drag-region />
        <span
          className="truncate font-mono text-xs text-muted-foreground max-sm:max-w-[8rem]"
          data-tauri-drag-region
        >
          Archivist
        </span>
      </div>
      <div className="flex shrink-0 items-center gap-1.5 px-2 sm:gap-2 sm:px-3">
        <TrafficButton color="close" label="Close" onClick={() => void win.close()} />
        <TrafficButton color="minimize" label="Minimize" onClick={() => void win.minimize()} />
        <TrafficButton
          color="maximize"
          label={maximized ? "Restore" : "Maximize"}
          onClick={() => void win.toggleMaximize()}
        />
      </div>
    </header>
  );
}
