import { Link } from "react-router-dom";
import type { ReactNode } from "react";

import { ArrowLeft } from "lucide-react";

import { Button } from "@/components/ui/button";

import { useT } from "@/i18n";

import { cn } from "@/lib/utils";

export function PageHeader({
  title,
  meta,
  backTo = "/",
  showBack = true,
  compact = false,
  className,
  actions,
}: {
  title: string;
  meta?: string;
  backTo?: string;
  showBack?: boolean;
  compact?: boolean;
  className?: string;
  actions?: ReactNode;
}) {
  const { t } = useT();

  return (
    <header
      className={cn(
        "flex shrink-0 items-center gap-2 border-b border-border py-2 sm:gap-4 sm:py-3",
        compact ? "px-3 sm:px-4" : "px-[var(--spacing-page)]",
        className,
      )}
    >
      {showBack && (
        <Link to={backTo} className="shrink-0">
          <Button variant="ghost" size="sm" className="max-sm:px-2">
            <ArrowLeft className="h-4 w-4" />
            <span className="max-sm:sr-only">{t("nav.back")}</span>
          </Button>
        </Link>
      )}
      <div className="min-w-0 flex-1">
        <h1
          className={cn(
            "truncate font-serif font-bold",
            compact ? "text-base sm:text-lg" : "text-xl sm:text-2xl",
          )}
        >
          {title}
        </h1>
        {meta && <p className="meta-kv truncate max-sm:hidden">{meta}</p>}
      </div>
      {actions && <div className="flex shrink-0 items-center gap-1">{actions}</div>}
    </header>
  );
}

