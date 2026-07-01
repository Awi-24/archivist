import { cn } from "@/lib/utils";

export function PageContainer({
  className,
  children,
  maxWidth = "2xl",
}: {
  className?: string;
  children: React.ReactNode;
  maxWidth?: "md" | "2xl" | "3xl" | "full";
}) {
  const max =
    maxWidth === "md"
      ? "max-w-md"
      : maxWidth === "3xl"
        ? "max-w-3xl"
        : maxWidth === "full"
          ? "max-w-full"
          : "max-w-2xl";
  return (
    <div
      className={cn(
        "mx-auto w-full min-w-0 stack-section p-[var(--spacing-page)]",
        max,
        className,
      )}
    >
      {children}
    </div>
  );
}
