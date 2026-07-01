import { MarkdownContent } from "@/components/MarkdownContent";
import type { ContentBlock } from "@/types/messages";
import { ToolCallBlock } from "./blocks/ToolCallBlock";
import { PrismaFunnel } from "./blocks/PrismaFunnel";
import { PaperCard } from "./blocks/PaperCard";
import { PaperBatch } from "./blocks/PaperBatch";
import { ReportCard } from "./blocks/ReportCard";
import { CheckpointCard } from "./blocks/CheckpointCard";

export function ContentBlockRenderer({
  block,
  i,
}: {
  block: ContentBlock;
  i: number;
  messageId: string;
}) {
  if (block.type === "text") {
    return <MarkdownContent key={i} content={block.text} />;
  }
  if (block.type === "tool_call") {
    if (block.tool_name === "ask_user") return null;
    return <ToolCallBlock key={i} block={block} />;
  }
  if (block.type === "multi_choice") return null;
  if (block.type === "checkpoint") {
    return <CheckpointCard key={i} block={block} />;
  }
  if (block.type === "prisma_funnel") return <PrismaFunnel key={i} block={block} />;
  if (block.type === "paper_card") return <PaperCard key={i} block={block} />;
  if (block.type === "paper_batch") return <PaperBatch key={i} block={block} />;
  if (block.type === "report") return <ReportCard key={i} block={block} />;
  return null;
}
