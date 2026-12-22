import { useEffect, useMemo, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { ExtraProps } from "react-markdown";
import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

type Props = {
  content: string;
  className?: string;
};

/** Initial checked state for GFM task-list items (`- [ ]` / `- [x]`). */
function parseTaskChecks(content: string): boolean[] {
  const out: boolean[] = [];
  const re = /^\s*[-*+]\s+\[([ xX])\]/gm;
  let match: RegExpExecArray | null;
  while ((match = re.exec(content)) !== null) {
    out.push(match[1].toLowerCase() === "x");
  }
  return out;
}

export function MarkdownContent({ content, className = "" }: Props) {
  const checkboxIndex = useRef(0);
  const [taskChecks, setTaskChecks] = useState<boolean[]>(() => parseTaskChecks(content));

  useEffect(() => {
    setTaskChecks(parseTaskChecks(content));
    checkboxIndex.current = 0;
  }, [content]);

  const components = useMemo(
    () => ({
      a: ({ href, children }: ComponentProps<"a">) => (
        <a href={href} target="_blank" rel="noopener noreferrer" className="text-foreground underline">
          {children}
        </a>
      ),
      code: ({ className: codeClass, children }: ComponentProps<"code">) => {
        const isBlock = codeClass?.includes("language-");
        if (isBlock) {
          return (
            <pre className="my-2 overflow-x-auto rounded-md border-2 border-border bg-[#1a1a1a] p-3 text-xs">
              <code className="text-paper">{children}</code>
            </pre>
          );
        }
        return <code>{children}</code>;
      },
      input: ({ checked, disabled: _disabled, type, ...props }: ComponentProps<"input"> & ExtraProps) => {
        if (type !== "checkbox") {
          return <input type={type} checked={checked} {...props} />;
        }

        const idx = checkboxIndex.current++;
        const isChecked = taskChecks[idx] ?? Boolean(checked);

        return (
          <input
            {...props}
            type="checkbox"
            checked={isChecked}
            className="markdown-task-checkbox"
            onChange={(e) => {
              setTaskChecks((prev) => {
                const next = prev.length ? [...prev] : parseTaskChecks(content);
                next[idx] = e.target.checked;
                return next;
              });
            }}
          />
        );
      },
    }),
    [content, taskChecks],
  );

  checkboxIndex.current = 0;

  return (
    <div className={cn("chat-markdown", className)}>
      <ReactMarkdown remarkPlugins={[remarkGfm]} components={components}>
        {content}
      </ReactMarkdown>
    </div>
  );
}
