-- Prevents re-importing the same article from the same source into the same review.
-- The DOI index (001) handles cross-source deduplication; this handles same-source.
CREATE UNIQUE INDEX IF NOT EXISTS records_source_review
    ON records(review_id, source, source_id);
