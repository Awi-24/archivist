import { Badge } from "@/components/ui/badge";
import { useT } from "@/i18n";

type Decision = "include" | "exclude" | "maybe" | string | null | undefined;

export function StatusBadge({ decision }: { decision: Decision }) {
  const { t } = useT();
  if (!decision) return null;

  const variant =
    decision === "include"
      ? "success"
      : decision === "exclude"
        ? "destructive"
        : decision === "maybe"
          ? "warning"
          : "outline";

  const label =
    decision === "include"
      ? t("decision.include")
      : decision === "exclude"
        ? t("decision.exclude")
        : decision === "maybe"
          ? t("decision.maybe")
          : decision;

  return <Badge variant={variant}>{label}</Badge>;
}
