ALTER TABLE reviews ADD COLUMN parent_review_id TEXT REFERENCES reviews(id) ON DELETE SET NULL;
ALTER TABLE reviews ADD COLUMN focus_note TEXT;
