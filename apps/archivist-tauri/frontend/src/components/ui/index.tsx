import React from "react";

// ── Button ────────────────────────────────────────────────────────────────────

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "outline" | "ghost" | "danger" | "accent";
  size?: "sm" | "md";
}

export function Button({ variant = "primary", size = "md", className = "", children, ...props }: ButtonProps) {
  const sizes = { sm: "px-2.5 py-1 text-xs", md: "px-4 py-2 text-sm" };
  const variants: Record<string, string> = {
    primary: "bg-ink text-bg neo-btn",
    outline: "bg-transparent text-ink neo-btn hover:bg-ink hover:text-bg",
    ghost:   "bg-transparent text-muted border border-transparent hover:border-ink hover:text-ink transition-colors cursor-pointer",
    danger:  "bg-danger text-bg neo-btn neo-danger",
    accent:  "bg-accent text-bg neo-btn neo-accent",
  };
  return (
    <button
      className={`inline-flex items-center gap-1.5 font-sans font-bold tracking-wide ${sizes[size]} ${variants[variant]} ${className}`}
      {...props}
    >
      {children}
    </button>
  );
}

// ── Badge ─────────────────────────────────────────────────────────────────────

interface BadgeProps { label: string; color?: "green" | "red" | "amber" | "gray" | "blue" }

export function Badge({ label, color = "gray" }: BadgeProps) {
  const colors: Record<string, string> = {
    green: "bg-accent text-bg",
    red:   "bg-danger text-bg",
    amber: "bg-yellow-600 text-bg",
    gray:  "bg-muted text-bg",
    blue:  "bg-blue-600 text-bg",
  };
  return (
    <span className={`inline-flex items-center px-1.5 py-0.5 text-[10px] font-mono font-bold uppercase tracking-wider ${colors[color]}`}>
      {label}
    </span>
  );
}

// ── Card ──────────────────────────────────────────────────────────────────────

export function Card({ children, className = "" }: { children: React.ReactNode; className?: string }) {
  return (
    <div className={`neo-card p-3 ${className}`}>
      {children}
    </div>
  );
}

// ── Input ─────────────────────────────────────────────────────────────────────

interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string;
}

export function Input({ label, className = "", ...props }: InputProps) {
  return (
    <div className="flex flex-col gap-1">
      {label && <span className="label-upper">{label}</span>}
      <input
        className={`border-1.5 border-ink bg-surface px-2.5 py-1.5 text-sm font-mono text-ink placeholder:text-muted focus:outline-none focus:ring-1 focus:ring-accent ${className}`}
        {...props}
      />
    </div>
  );
}

// ── Textarea ──────────────────────────────────────────────────────────────────

export function Textarea({ label, className = "", ...props }: { label?: string } & React.TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return (
    <div className="flex flex-col gap-1">
      {label && <span className="label-upper">{label}</span>}
      <textarea
        className={`border border-ink bg-surface px-2.5 py-1.5 text-sm font-mono text-ink placeholder:text-muted focus:outline-none focus:ring-1 focus:ring-accent resize-none ${className}`}
        {...props}
      />
    </div>
  );
}

// ── Select ────────────────────────────────────────────────────────────────────

export function Select({ label, options, className = "", ...props }: {
  label?: string;
  options: { value: string; label: string }[];
} & React.SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <div className="flex flex-col gap-1">
      {label && <span className="label-upper">{label}</span>}
      <select
        className={`border border-ink bg-surface px-2.5 py-1.5 text-sm font-sans text-ink focus:outline-none focus:ring-1 focus:ring-accent ${className}`}
        {...props}
      >
        {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
    </div>
  );
}

// ── SectionLabel ──────────────────────────────────────────────────────────────

export function SectionLabel({ children }: { children: React.ReactNode }) {
  return <div className="label-upper border-b border-ink pb-1 mb-3">{children}</div>;
}

// ── ProgressBar ───────────────────────────────────────────────────────────────

export function ProgressBar({ value, max }: { value: number; max: number }) {
  const pct = max > 0 ? Math.min(100, (value / max) * 100) : 0;
  return (
    <div className="h-1 bg-muted/20 w-full border border-ink/10">
      <div className="h-full bg-accent transition-all duration-300" style={{ width: `${pct}%` }} />
    </div>
  );
}

// ── Divider ───────────────────────────────────────────────────────────────────

export function Divider() {
  return <hr className="border-t border-ink/20 my-2" />;
}

// ── Spinner ───────────────────────────────────────────────────────────────────

export function Spinner({ size = 16 }: { size?: number }) {
  return (
    <svg className="spin" width={size} height={size} viewBox="0 0 16 16" fill="none">
      <circle cx="8" cy="8" r="6" stroke="#1A1A1A" strokeWidth="1.5" strokeDasharray="28" strokeDashoffset="8" />
    </svg>
  );
}
