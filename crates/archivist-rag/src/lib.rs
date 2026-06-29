pub mod embed;
pub mod pdf;
pub mod retrieval;

pub use embed::{bytes_to_embedding, embedding_to_bytes, OllamaEmbedder, OpenAiCompatEmbedder};
pub use pdf::{chunk_text, extract_text};
pub use retrieval::{build_fulltext_prompt, cosine_similarity, rag_query, top_k_chunks};
