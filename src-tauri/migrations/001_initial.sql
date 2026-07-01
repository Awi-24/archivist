CREATE TABLE reviews (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    project_dir  TEXT NOT NULL,
    research_q   TEXT,
    protocol     TEXT,
    phase        TEXT NOT NULL DEFAULT 'setup',
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE messages (
    id          TEXT PRIMARY KEY,
    review_id   TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    role        TEXT NOT NULL CHECK(role IN ('user','assistant')),
    turn_index  INTEGER NOT NULL,
    blocks      TEXT NOT NULL DEFAULT '[]',
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(review_id, turn_index)
);
CREATE INDEX idx_messages_review ON messages(review_id, turn_index);

CREATE TABLE papers (
    id              TEXT PRIMARY KEY,
    review_id       TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    source          TEXT NOT NULL,
    source_id       TEXT NOT NULL,
    title           TEXT NOT NULL,
    authors         TEXT NOT NULL DEFAULT '[]',
    year            INTEGER,
    abstract        TEXT,
    doi             TEXT,
    citations       INTEGER,
    oa_url          TEXT,
    pdf_path        TEXT,
    screening_state TEXT NOT NULL DEFAULT 'identified',
    exclusion_phase TEXT,
    exclusion_reason TEXT,
    model_used      TEXT,
    created_at      TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(review_id, source, source_id)
);
CREATE INDEX idx_papers_review_state ON papers(review_id, screening_state);

CREATE TABLE screening_events (
    id         TEXT PRIMARY KEY,
    paper_id   TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    phase      TEXT NOT NULL,
    decision   TEXT NOT NULL,
    model      TEXT,
    rationale  TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE checkpoints (
    id             TEXT PRIMARY KEY,
    review_id      TEXT NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    message_id     TEXT REFERENCES messages(id),
    label          TEXT NOT NULL,
    paper_counts   TEXT NOT NULL,
    state_snapshot TEXT NOT NULL,
    created_at     TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX idx_checkpoints_review ON checkpoints(review_id, created_at);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
