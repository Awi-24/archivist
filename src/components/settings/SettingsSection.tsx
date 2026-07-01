import { cn } from "@/lib/utils";

type SettingsSectionProps = {
  title: string;
  description?: string;
  children: React.ReactNode;
  columns?: 1 | 2 | 3;
  className?: string;
};

export function SettingsSection({ title, description, children, columns = 2, className }: SettingsSectionProps) {
  const gridClass =
    columns === 1
      ? "grid-cols-1"
      : columns === 3
        ? "grid-cols-1 sm:grid-cols-2 xl:grid-cols-3"
        : "grid-cols-1 sm:grid-cols-2";

  return (
    <section className={cn("stack-section", className)}>
      <div className="border-b border-border pb-2">
        <h2 className="font-serif text-lg font-semibold">{title}</h2>
        {description && <p className="mt-1 font-mono text-xs text-muted-foreground">{description}</p>}
      </div>
      <div className={cn("grid gap-4", gridClass)}>{children}</div>
    </section>
  );
}
