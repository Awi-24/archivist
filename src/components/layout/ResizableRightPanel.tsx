import { useCallback, useRef } from "react";
import { useLayoutStore } from "@/stores/layoutStore";

const MIN_W = 280;
const MAX_W = 560;

export function ResizableRightPanel({ children }: { children: React.ReactNode }) {
  const width = useLayoutStore((s) => s.projectPanelWidth);
  const setWidth = useLayoutStore((s) => s.setProjectPanelWidth);
  const dragging = useRef(false);

  const onPointerDown = useCallback(
    (e: React.PointerEvent) => {
      e.preventDefault();
      dragging.current = true;
      const startX = e.clientX;
      const startW = width;

      const onMove = (ev: PointerEvent) => {
        if (!dragging.current) return;
        const delta = startX - ev.clientX;
        setWidth(startW + delta);
      };

      const onUp = () => {
        dragging.current = false;
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
      };

      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
    },
    [width, setWidth],
  );

  const clamped = Math.min(MAX_W, Math.max(MIN_W, width));

  return (
    <aside
      className="relative flex h-full min-h-0 min-w-0 shrink-0 flex-col overflow-hidden border-l border-border bg-muted/30"
      style={{ width: clamped }}
    >
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize panel"
        className="absolute inset-y-0 left-0 z-10 w-1.5 cursor-col-resize hover:bg-primary/20 active:bg-primary/30"
        onPointerDown={onPointerDown}
      />
      {children}
    </aside>
  );
}
