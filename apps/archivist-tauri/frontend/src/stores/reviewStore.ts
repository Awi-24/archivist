import { create } from "zustand";
import type { Review } from "../api/types";

interface ReviewStore {
  reviews: Review[];
  activeReview: Review | null;
  setReviews: (r: Review[]) => void;
  setActiveReview: (r: Review | null) => void;
}

export const useReviewStore = create<ReviewStore>((set) => ({
  reviews: [],
  activeReview: null,
  setReviews: (reviews) => set({ reviews }),
  setActiveReview: (activeReview) => set({ activeReview }),
}));
