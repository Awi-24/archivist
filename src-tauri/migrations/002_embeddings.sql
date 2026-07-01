CREATE TABLE pdf_chunks (
    id        TEXT PRIMARY KEY,
    paper_id  TEXT NOT NULL REFERENCES papers(id) ON DELETE CASCADE,
    chunk_idx INTEGER NOT NULL,
    text      TEXT NOT NULL,
    embedding BLOB
);
CREATE INDEX idx_chunks_paper ON pdf_chunks(paper_id);
