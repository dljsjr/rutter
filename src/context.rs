use crate::block::Kind;

#[derive(Debug, Clone, PartialEq)]
pub struct ContextBlock {
    pub kind: Kind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextEntry {
    pub id: String,
    pub timestamp: String,
    pub blocks: Vec<ContextBlock>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fork {
    pub entry_id: String,
    pub children: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContextWindow {
    pub session_id: String,
    pub anchor_id: String,
    pub entries: Vec<ContextEntry>,
    pub fork: Option<Fork>,
}
