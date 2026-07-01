import { cn } from "@/lib/utils";

export function PaperPanel({
  className,
  children,
  noShadow,
}: {
  className?: string;
  children: React.ReactNode;
  noShadow?: boolean;
}) {
  return (
    <div
      className={cn(
        "paper-surface flex min-h-0 flex-1 flex-col overflow-hidden rounded-md",
        noShadow && "shadow-none",
        className,
      )}
    >
      {children}
    </div>
  );
}
