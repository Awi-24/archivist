import { useT } from "@/i18n";

export function MessageBubble({
  role,
  children,
}: {
  role: "user" | "assistant";
  children: React.ReactNode;
}) {
  const { t } = useT();
  const isUser = role === "user";

  return (
    <div
      className={`animate-in rounded-md border p-3 sm:p-4 ${
        isUser
          ? "ml-4 sm:ml-12 md:ml-16 border-primary/25 bg-primary/5"
          : "mr-4 sm:mr-12 md:mr-16 border-border bg-paper"
      }`}
    >
      <p className="terminal-label mb-2">
        {isUser ? `// ${t("chat.you").toUpperCase()}` : `// ${t("chat.assistant").toUpperCase()}`}
      </p>
      <div className="space-y-2">{children}</div>
    </div>
  );
}
