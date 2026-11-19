use crate::block::Kind;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContextBlock {
    pub kind: Kind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContextEntry {
    pub id: String,
    pub timestamp: String,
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
