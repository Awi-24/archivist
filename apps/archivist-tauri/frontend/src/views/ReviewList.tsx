import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import * as api from "../api";
import type { Review } from "../api/types";
import { Button, Card, Input, SectionLabel, Textarea } from "../components/ui";
import { useReviewStore } from "../stores/reviewStore";

export function ReviewList() {
  const [reviews, setReviews] = useState<Review[]>([]);
  const [creating, setCreating] = useState(false);
  const [form, setForm] = useState({ title: "", question: "", inclusion: "", exclusion: "" });
  const [error, setError] = useState("");
  const navigate = useNavigate();
  const { setActiveReview } = useReviewStore();

  useEffect(() => {
    api.listReviews().then(setReviews).catch(console.error);
  }, []);

  async function handleCreate() {
    if (!form.title || !form.question) { setError("Title and research question are required"); return; }
    try {
      const r = await api.createReview(
        form.title, form.question,
        form.inclusion.split("\n").map(s => s.trim()).filter(Boolean),
        form.exclusion.split("\n").map(s => s.trim()).filter(Boolean),
      );
      setActiveReview(r);
      navigate("/screen");
    } catch (e: any) { setError(String(e)); }
  }

  function handleSelect(r: Review) {
    setActiveReview(r);
    navigate("/screen");
  }

  return (
    <div className="p-6 max-w-2xl mx-auto flex flex-col gap-6">
      <div>
        <h1 className="text-2xl font-bold">ARCHIVIST</h1>
        <p className="text-sm text-muted font-mono">Local-first systematic review</p>
      </div>

      {reviews.length > 0 && (
        <div>
          <SectionLabel>EXISTING REVIEWS</SectionLabel>
          <div className="flex flex-col gap-2">
            {reviews.map((r) => (
              <button
                key={r.id}
                onClick={() => handleSelect(r)}
                className="text-left border border-ink p-3 hover:bg-ink hover:text-bg transition-colors group"
              >
                <div className="font-bold text-sm">{r.title}</div>
                <div className="text-xs text-muted font-mono mt-0.5 group-hover:text-bg/70 truncate">
                  {r.research_question}
                </div>
              </button>
            ))}
          </div>
        </div>
      )}

      {!creating ? (
        <Button onClick={() => setCreating(true)} variant="outline">+ NEW REVIEW</Button>
      ) : (
        <Card>
          <SectionLabel>NEW REVIEW</SectionLabel>
          <div className="flex flex-col gap-3">
            <Input label="Title" value={form.title} onChange={e => setForm(f => ({...f, title: e.target.value}))} placeholder="e.g. DL for medical imaging" />
            <Textarea label="Research Question" rows={3} value={form.question} onChange={e => setForm(f => ({...f, question: e.target.value}))} placeholder="Does deep learning improve diagnostic accuracy in medical imaging?" />
            <Textarea label="Inclusion Criteria (one per line)" rows={3} value={form.inclusion} onChange={e => setForm(f => ({...f, inclusion: e.target.value}))} placeholder="deep learning&#10;medical imaging&#10;after 2015" />
            <Textarea label="Exclusion Criteria (one per line)" rows={3} value={form.exclusion} onChange={e => setForm(f => ({...f, exclusion: e.target.value}))} placeholder="review articles&#10;before 2010" />
            {error && <p className="text-xs text-danger font-mono">{error}</p>}
            <div className="flex gap-2">
              <Button onClick={handleCreate}>CREATE</Button>
              <Button variant="outline" onClick={() => setCreating(false)}>CANCEL</Button>
            </div>
          </div>
        </Card>
      )}
    </div>
  );
}
