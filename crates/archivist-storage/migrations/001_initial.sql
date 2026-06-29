-- Reviews: the top-level unit of work, one per PRISMA review protocol.
CREATE TABLE IF NOT EXISTS reviews (
    id                 TEXT PRIMARY KEY,
    title              TEXT NOT NULL,
    research_question  TEXT NOT NULL,
    inclusion_criteria TEXT NOT NULL,   -- JSON array of strings
    exclusion_criteria TEXT NOT NULL,   -- JSON array of strings
    created_at         TEXT NOT NULL
);

-- Queries: a search expression run against a specific source.
CREATE TABLE IF NOT EXISTS queries (
    id           TEXT PRIMARY KEY,
    review_id    TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    source       TEXT NOT NULL,
    expression   TEXT NOT NULL,
    executed_at  TEXT,
    result_count INTEGER
);

-- Records: one normalized article/paper entry.
CREATE TABLE IF NOT EXISTS records (
    id              TEXT PRIMARY KEY,
    review_id       TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    title           TEXT NOT NULL,
    authors         TEXT NOT NULL,   -- JSON array of strings
    year            INTEGER,
    doi             TEXT,
    abstract_text   TEXT,
    source          TEXT NOT NULL,
    source_id       TEXT NOT NULL,   -- source-internal id (e.g. OpenAlex work id)
    screening_state TEXT NOT NULL DEFAULT 'Identified',
    created_at      TEXT NOT NULL
);

-- Prevents importing the same DOI twice per review.
CREATE UNIQUE INDEX IF NOT EXISTS records_doi_review
    ON records(review_id, doi) WHERE doi IS NOT NULL;

CREATE INDEX IF NOT EXISTS records_review_state
    ON records(review_id, screening_state);

-- Screening events: immutable audit log — one row per AI or human decision.
CREATE TABLE IF NOT EXISTS screening_events (
    id         TEXT PRIMARY KEY,
    record_id  TEXT NOT NULL REFERENCES records(id) ON DELETE CASCADE,
    phase      TEXT NOT NULL,   -- 'title' | 'abstract' | 'fulltext' | 'manual'
    decision   TEXT NOT NULL,   -- 'include' | 'exclude' | 'uncertain'
    model      TEXT,            -- NULL for human decisions
    rationale  TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS events_record
    ON screening_events(record_id);
