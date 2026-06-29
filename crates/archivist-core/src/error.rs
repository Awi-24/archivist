use thiserror::Error;

#[derive(Debug, Error)]
pub enum ArchivistError {
    #[error("storage: {0}")]
    Storage(String),

    #[error("http: {0}")]
    Http(String),

    #[error("llm: {0}")]
    Llm(String),

    #[error("source '{name}': {message}")]
    Source { name: String, message: String },

    #[error("serialization: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("{0}")]
    Other(String),
}
