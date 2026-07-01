import { useEffect, useState } from "react";

export type Breakpoint = "sm" | "md" | "lg";

function getBreakpoint(width = window.innerWidth): Breakpoint {
  if (width < 768) return "sm";
  if (width < 1024) return "md";
  return "lg";
}

export function useBreakpoint(): Breakpoint {
  const [breakpoint, setBreakpoint] = useState<Breakpoint>(() =>
    typeof window !== "undefined" ? getBreakpoint() : "lg",
  );

  useEffect(() => {
    const onResize = () => setBreakpoint(getBreakpoint());
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  return breakpoint;
}

export function useIsNarrow(): boolean {
  return useBreakpoint() === "sm";
}
