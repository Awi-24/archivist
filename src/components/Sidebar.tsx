import { Link } from "react-router-dom";
import { Plus } from "lucide-react";
import { Button } from "@/components/ui/button";
import { useSessionStore } from "@/stores/sessionStore";

export function Sidebar() {
  const sessions = useSessionStore((s) => s.sessions);
  const activeId = useSessionStore((s) => s.activeId);

  return (
    <aside className="flex w-56 flex-col border-r bg-muted/30">
      <div className="border-b p-3">
        <Link to="/" className="block">
          <Button variant="outline" size="sm" className="w-full">
            <Plus className="h-4 w-4" />
            Nova revisão
          </Button>
        </Link>
      </div>
      <nav className="flex-1 overflow-y-auto p-2">
        {sessions.length === 0 ? (
          <p className="p-2 text-xs text-muted-foreground">Nenhuma sessão ainda</p>
        ) : (
          sessions.map((s) => (
            <Link
              key={s.id}
              to={`/chat/${s.id}`}
              className={`block rounded-md px-3 py-2 text-sm hover:bg-accent ${
                s.id === activeId ? "bg-accent font-medium" : ""
              }`}
            >
              {s.name}
            </Link>
          ))
        )}
      </nav>
    </aside>
  );
}
