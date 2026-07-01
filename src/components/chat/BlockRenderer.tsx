import type { UiBlock } from "@/types/messages";
import { ReportCard } from "./blocks/ReportCard";
import { PrismaFunnel } from "./blocks/PrismaFunnel";
import { PaperBatch } from "./blocks/PaperBatch";
import { PaperCard } from "./blocks/PaperCard";
import { CheckpointCard } from "./blocks/CheckpointCard";

export function UiBlockRenderer({ block }: { block: UiBlock }) {
  switch (block.type) {
    case "report":
      return <ReportCard block={block} />;
    case "prisma_funnel":
      return <PrismaFunnel block={block} />;
    case "paper_batch":
      return <PaperBatch block={block} />;
    case "paper_card":
      return <PaperCard block={block} />;
    case "checkpoint":
      return <CheckpointCard block={block} />;
    default:
      return null;
  }
}
