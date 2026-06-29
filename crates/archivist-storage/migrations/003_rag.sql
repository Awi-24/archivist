-- Tracks PDF acquisition status per record.
CREATE TABLE IF NOT EXISTS pdf_acquisitions (
    id            TEXT PRIMARY KEY,
    record_id     TEXT NOT NULL REFERENCES records(id) ON DELETE CASCADE,
    pdf_url       TEXT,
    local_path    TEXT,
    -- pending | downloaded | closed_access | no_doi | failed
    status        TEXT NOT NULL DEFAULT 'pending',
    error_msg     TEXT,
    downloaded_at TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS pdf_acq_record ON pdf_acquisitions(record_id);

-- Text chunks extracted from PDFs, with optional vector embeddings for RAG.
CREATE TABLE IF NOT EXISTS text_chunks (
    id          TEXT PRIMARY KEY,
    record_id   TEXT NOT NULL REFERENCES records(id) ON DELETE CASCADE,
    chunk_index INTEGER NOT NULL,
    content     TEXT NOT NULL,
    -- Vec<f32> as little-endian bytes; NULL until embedding step runs.
    embedding   BLOB,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS chunks_record ON text_chunks(record_id, chunk_index);
