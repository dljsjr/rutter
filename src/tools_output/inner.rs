use serde::{Serialize, Serializer};

use super::ToolCount;
use crate::harness::{InnerOutcome, ParentAttribution};
use crate::output::ScopeLine;

#[derive(Serialize)]
pub struct CallRow {
    pub session_id: String,
    pub record_id: String,
    pub call_id: String,
    pub timestamp: String,
    pub tool: String,
    #[serde(serialize_with = "serialize_outcome")]
    pub outcome: InnerOutcome,
    pub parent: Option<ParentRow>,
    pub arguments: Option<String>,
    pub arguments_bytes: Option<u64>,
    pub result: Option<String>,
    pub failure: Option<String>,
}

#[derive(Serialize)]
pub struct ParentRow {
    pub call_id: String,
    pub entry_id: String,
    #[serde(serialize_with = "serialize_attribution")]
    pub attribution: ParentAttribution,
}

#[derive(Serialize)]
pub struct Report {
    pub calls: Vec<CallRow>,
    pub total: usize,
    pub by_tool: Vec<ToolCount>,
    pub scope: ScopeLine,
}

fn outcome_label(outcome: InnerOutcome) -> &'static str {
    match outcome {
        InnerOutcome::Ok => "ok",
        InnerOutcome::Error => "error",
        InnerOutcome::Unfinished => "unfinished",
        InnerOutcome::Unknown => "unknown",
    }
}

fn attribution_label(attribution: ParentAttribution) -> &'static str {
    match attribution {
        ParentAttribution::Recorded => "recorded",
        ParentAttribution::Inferred => "inferred",
    }
}

fn serialize_outcome<S: Serializer>(
    outcome: &InnerOutcome,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(outcome_label(*outcome))
}

fn serialize_attribution<S: Serializer>(
    attribution: &ParentAttribution,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(attribution_label(*attribution))
}
