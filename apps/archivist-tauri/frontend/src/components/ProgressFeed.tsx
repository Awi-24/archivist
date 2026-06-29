import { useProgressStore } from "../stores/progressStore";
import { Badge, ProgressBar } from "./ui";

const DECISION_COLOR: Record<string, "green" | "red" | "amber" | "gray"> = {
  include:     "green",
  included:    "green",
  exclude:     "red",
  excluded:    "red",
  uncertain:   "amber",
  downloaded:  "green",
  "closed access": "red",
  failed:      "red",
};

export function ProgressFeed() {
  const { active, current, total, items, phase } = useProgressStore();
  if (!active && items.length === 0) return null;

  return (
    <div className="border border-ink bg-surface p-3 flex flex-col gap-2">
      <div className="flex items-center justify-between">
        <span className="label-upper">{phase.toUpperCase()} PROGRESS</span>
        <span className="text-xs font-mono text-muted">{current} / {total}</span>
      </div>
      <ProgressBar value={current} max={total} />
      <div className="flex flex-col-reverse gap-0.5 max-h-48 overflow-y-auto">
        {items.map((item) => (
          <div key={item.id} className="flex items-center justify-between gap-2 py-0.5">
            <span className="text-xs font-mono text-muted truncate flex-1">{item.label}</span>
            <Badge
              label={item.status.toUpperCase()}
              color={DECISION_COLOR[item.status.toLowerCase()] ?? "gray"}
            />
          </div>
        ))}
      </div>
    </div>
  );
}
