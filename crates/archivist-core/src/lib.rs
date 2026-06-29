pub mod error;
pub mod state;
pub mod traits;
pub mod types;

pub use error::ArchivistError;
pub use state::{ScreeningDecision, ScreeningEvent, ScreeningPhase, ScreeningState};
pub use traits::{ChatMessage, ChatRequest, ChatResponse, Embedder, LlmProvider, Role, Source};
pub use types::{NewReview, Query, Record, Review};
