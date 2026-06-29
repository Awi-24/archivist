import { useState } from "react";
import { NavLink } from "react-router-dom";
import * as api from "../api";
import { useReviewStore } from "../stores/reviewStore";

const navItems = [
  { to: "/chat",     label: "CHAT" },
  { to: "/search",   label: "SEARCH" },
  { to: "/screen",   label: "SCREENING" },
  { to: "/manual",   label: "MANUAL REVIEW" },
  { to: "/docs",     label: "DOCUMENTS" },
  { to: "/export",   label: "EXPORT" },
];

export function Sidebar() {
  const { reviews, activeReview, setReviews, setActiveReview } = useReviewStore();
  const [open, setOpen] = useState(false);

  async function refreshReviews() {
    try {
      const list = await api.listReviews();
      setReviews(list);
      return list;
    } catch { return []; }
  }

  async function toggleOpen() {
    if (!open) await refreshReviews();
    setOpen(v => !v);
  }

  return (
    <aside className="w-[220px] border-r border-ink bg-bg flex flex-col shrink-0" style={{ boxShadow: "2px 0 0 #1A1A1A" }}>
      {/* Review selector */}
      <div className="border-b border-ink">
        <button
          onClick={toggleOpen}
          className="w-full p-3 text-left hover:bg-ink/5 transition-colors"
        >
          <div className="label-upper mb-0.5">REVIEW</div>
          <div className="text-xs font-mono text-ink truncate leading-snug">
            {activeReview ? activeReview.title : <span className="text-muted italic">no review selected</span>}
          </div>
          <div className="text-[10px] text-muted mt-0.5">{open ? "▲ close" : "▼ switch"}</div>
        </button>

        {open && (
          <div className="border-t border-ink/20 bg-surface max-h-48 overflow-y-auto">
            {reviews.length === 0 ? (
              <div className="px-3 py-2 text-xs font-mono text-muted italic">
                No reviews found. Create one in Chat.
              </div>
            ) : (
              reviews.map(r => (
                <button
                  key={r.id}
                  onClick={() => { setActiveReview(r); setOpen(false); }}
                  className={`w-full text-left px-3 py-2 text-xs font-mono border-b border-ink/10 last:border-0 transition-colors ${
                    activeReview?.id === r.id ? "bg-ink text-bg" : "hover:bg-ink/10"
                  }`}
                >
                  <div className="font-bold truncate">{r.title}</div>
                  <div className="text-muted text-[10px] truncate">{r.research_question.slice(0, 60)}…</div>
                </button>
              ))
            )}
          </div>
        )}
      </div>

      {/* Navigation */}
      <nav className="flex-1 p-2 flex flex-col gap-0.5 overflow-y-auto">
        {navItems.map((item) => (
          <NavLink
            key={item.to}
            to={item.to}
            className={({ isActive }) =>
              `block px-2 py-1.5 text-xs font-bold tracking-wider border transition-colors ${
                isActive
                  ? "border-ink bg-ink text-bg"
                  : "border-transparent text-ink hover:border-ink/40"
              }`
            }
          >
            {item.label}
          </NavLink>
        ))}
      </nav>

      {/* Settings at bottom */}
      <div className="border-t border-ink p-2">
        <NavLink
          to="/settings"
          className={({ isActive }) =>
            `block px-2 py-1.5 text-xs font-bold tracking-wider border transition-colors ${
              isActive
                ? "border-ink bg-ink text-bg"
                : "border-transparent text-ink hover:border-ink/40"
            }`
          }
        >
          SETTINGS
        </NavLink>
      </div>
    </aside>
  );
}
