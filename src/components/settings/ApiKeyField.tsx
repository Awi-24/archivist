import { KeyRound } from "lucide-react";
import { FormField } from "@/components/ui/form-field";
import { Input } from "@/components/ui/input";
import { Badge } from "@/components/ui/badge";
import { useT } from "@/i18n";

export function ApiKeyField({
  label,
  hint,
  configured,
  value,
  onChange,
  placeholder,
}: {
  label: string;
  hint: string;
  configured: boolean;
  value: string;
  onChange: (v: string) => void;
  placeholder: string;
}) {
  const { t } = useT();

  return (
    <FormField
      label={
        <span className="flex items-center gap-2">
          {label}
          {configured && (
            <Badge variant="success" className="gap-1">
              <KeyRound className="h-3 w-3" />
              {t("settings.configured")}
            </Badge>
          )}
        </span>
      }
      hint={hint}
    >
      <Input
        type="password"
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={configured ? t("settings.keyPlaceholder") : placeholder}
      />
    </FormField>
  );
}
