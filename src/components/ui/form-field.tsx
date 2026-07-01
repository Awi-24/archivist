import * as React from "react";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";

export interface FormFieldProps {
  label?: React.ReactNode;
  hint?: string;
  error?: string;
  children: React.ReactNode;
  className?: string;
}

export function FormField({ label, hint, error, children, className }: FormFieldProps) {
  return (
    <div className={cn("stack-field", className)}>
      {label && <Label>{label}</Label>}
      {children}
      {hint && !error && <p className="meta-kv">{hint}</p>}
      {error && <p className="font-mono text-xs text-destructive">{error}</p>}
    </div>
  );
}
