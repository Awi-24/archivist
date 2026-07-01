import * as React from "react";
import { cn } from "@/lib/utils";

export interface BadgeProps extends React.HTMLAttributes<HTMLSpanElement> {
  variant?: "default" | "success" | "warning" | "destructive" | "outline";
}

export function Badge({ className, variant = "default", ...props }: BadgeProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center rounded-sm border border-border px-2 py-0.5 font-mono text-xs font-medium transition-colors",
        variant === "default" && "bg-paper text-foreground",
        variant === "success" && "bg-success/15 text-success",
        variant === "warning" && "bg-warning/20 text-foreground",
        variant === "destructive" && "bg-destructive/15 text-destructive",
        variant === "outline" && "border-border bg-transparent",
        className,
      )}
      {...props}
    />
  );
}
