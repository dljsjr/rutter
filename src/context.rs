use crate::block::Kind;
use serde::Serialize;
use serde::ser::SerializeStruct;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContextBlock {
    pub kind: Kind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boundary {
    Compaction { first_kept: Option<String> },
    BranchSummary,
}

impl Serialize for Boundary {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (kind, entry_id) = match self {
            Self::Compaction { first_kept } => ("compaction", first_kept.as_deref()),
            Self::BranchSummary => ("branch_summary", None),
        };
        let mut boundary = serializer.serialize_struct("Boundary", 2)?;
        boundary.serialize_field("kind", kind)?;
        boundary.serialize_field("entry_id", &entry_id)?;
        boundary.end()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContextEntry {
    pub id: String,
    pub timestamp: String,
    pub boundary: Option<Boundary>,
    pub blocks: Vec<ContextBlock>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fork {
    pub entry_id: String,
    pub children: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContextWindow {
    pub session_id: String,
    pub anchor_id: String,
    pub kinds: Vec<Kind>,
    pub entries: Vec<ContextEntry>,
    pub fork: Option<Fork>,
}
