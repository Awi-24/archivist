use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The screening lifecycle of a single Record.
/// Transitions are append-only: each phase records a ScreeningEvent in the DB
/// so the full audit trail is preserved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreeningState {
    Identified,
    Deduplicated,
    TitleInclude,
    TitleExclude,
    TitleUncertain,
    AbstractInclude,
    AbstractExclude,
    AbstractUncertain,
    FulltextFetched,
    Included,
    Excluded,
}

impl ScreeningState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Identified      => "Identified",
            Self::Deduplicated    => "Deduplicated",
            Self::TitleInclude    => "TitleInclude",
            Self::TitleExclude    => "TitleExclude",
            Self::TitleUncertain  => "TitleUncertain",
            Self::AbstractInclude => "AbstractInclude",
            Self::AbstractExclude => "AbstractExclude",
            Self::AbstractUncertain => "AbstractUncertain",
            Self::FulltextFetched => "FulltextFetched",
            Self::Included        => "Included",
            Self::Excluded        => "Excluded",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "Identified"       => Some(Self::Identified),
            "Deduplicated"     => Some(Self::Deduplicated),
            "TitleInclude"     => Some(Self::TitleInclude),
            "TitleExclude"     => Some(Self::TitleExclude),
            "TitleUncertain"   => Some(Self::TitleUncertain),
            "AbstractInclude"  => Some(Self::AbstractInclude),
            "AbstractExclude"  => Some(Self::AbstractExclude),
            "AbstractUncertain" => Some(Self::AbstractUncertain),
            "FulltextFetched"  => Some(Self::FulltextFetched),
            "Included"         => Some(Self::Included),
            "Excluded"         => Some(Self::Excluded),
            _                  => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreeningDecision {
    Include,
    Exclude,
    Uncertain,
}

impl ScreeningDecision {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Include   => "include",
            Self::Exclude   => "exclude",
            Self::Uncertain => "uncertain",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreeningPhase {
    Title,
    Abstract,
    Fulltext,
    Manual,
}

impl ScreeningPhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Title    => "title",
            Self::Abstract => "abstract",
            Self::Fulltext => "fulltext",
            Self::Manual   => "manual",
        }
    }
}

/// One AI (or human) decision recorded for a Record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreeningEvent {
    pub record_id: Uuid,
    pub phase: ScreeningPhase,
    pub decision: ScreeningDecision,
    /// None for human decisions.
    pub model: Option<String>,
    pub rationale: Option<String>,
}
