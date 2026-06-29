interface PrismaFunnelProps {
  counts: [string, number][];
}

const STAGES = [
  { states: ["Identified"],                                              label: "IDENTIFIED" },
  { states: ["TitleInclude", "TitleUncertain", "TitleExclude"],          label: "T1 TITLE" },
  { states: ["AbstractInclude", "AbstractUncertain", "AbstractExclude"], label: "T2 ABSTRACT" },
  { states: ["FulltextFetched"],                                         label: "T3 FULLTEXT" },
  { states: ["Included"],                                                label: "INCLUDED" },
];

function countFor(counts: [string, number][], states: string[]) {
  return states.reduce((acc, s) => acc + (counts.find(([k]) => k === s)?.[1] ?? 0), 0);
}

export function PrismaFunnel({ counts }: PrismaFunnelProps) {
  return (
    <div className="flex items-stretch gap-0">
      {STAGES.map((stage, i) => {
        const n = countFor(counts, stage.states);
        const isIncluded = stage.label === "INCLUDED";
        return (
          <div key={stage.label} className="flex items-stretch gap-0">
            <div
              className={`flex flex-col items-center justify-center border border-ink px-4 py-3 min-w-[110px] ${
                isIncluded ? "bg-accent text-bg border-accent" : "bg-surface"
              }`}
            >
              <div className="label-upper text-center" style={{ color: isIncluded ? "white" : undefined }}>
                {stage.label}
              </div>
              <div className={`text-2xl font-bold font-mono mt-1 ${isIncluded ? "text-bg" : "text-ink"}`}>
                {n}
              </div>
            </div>
            {i < STAGES.length - 1 && (
              <div className="flex items-center px-1 text-muted text-lg select-none">→</div>
            )}
          </div>
        );
      })}
    </div>
  );
}
