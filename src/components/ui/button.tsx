import * as React from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-md border border-border font-mono text-sm font-medium transition-[color,background-color,transform,box-shadow] duration-[var(--duration-fast)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-paper disabled:pointer-events-none disabled:opacity-50",
  {
    variants: {
      variant: {
        default:
          "bg-primary text-primary-foreground hover:-translate-y-px hover:shadow-[var(--shadow-brutal)] active:translate-y-0 active:shadow-none",
        secondary:
          "bg-secondary text-secondary-foreground hover:-translate-y-px hover:shadow-[var(--shadow-brutal)] active:translate-y-0",
        outline:
          "bg-paper text-foreground hover:bg-accent hover:-translate-y-px hover:shadow-[var(--shadow-brutal)] active:translate-y-0",
        success:
          "bg-success text-success-foreground border-success hover:-translate-y-px hover:shadow-[var(--shadow-brutal)] active:translate-y-0",
        ghost: "border-transparent bg-transparent hover:bg-accent",
        destructive: "bg-destructive text-destructive-foreground hover:-translate-y-px",
      },
      size: {
        default: "h-[var(--spacing-control)] px-4 py-2",
        sm: "h-8 px-3 text-xs",
        lg: "h-[var(--spacing-control-lg)] px-8",
        icon: "h-[var(--spacing-control)] w-[var(--spacing-control)]",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

export interface ButtonProps
  extends React.ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

export function Button({ className, variant, size, asChild = false, ...props }: ButtonProps) {
  const Comp = asChild ? Slot : "button";
  return <Comp className={cn(buttonVariants({ variant, size, className }))} {...props} />;
}

export { buttonVariants };
