use std::fmt::Write;

use serde::{Serialize, Serializer};

use super::{ToolCount, tool_label, write_indented, write_summary};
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

fn write_parent(output: &mut String, parent: Option<&ParentRow>) {
    match parent {
        Some(parent) => {
            let _ = writeln!(
                output,
                "    parent call {}  entry {}  {}",
                parent.call_id,
                parent.entry_id,
                attribution_label(parent.attribution),
            );
        }
        None => output.push_str("    no parent link\n"),
    }
}

/// An excerpt shares the line of its label. A full value goes below it, indented
/// further, so that its lines cannot pass for the next label.
fn write_value(output: &mut String, label: &str, text: &str, full: bool) {
    if full {
        let _ = writeln!(output, "    {label}:");
        write_indented(output, "        ", text);
    } else {
        let _ = writeln!(output, "    {label}: {text}");
    }
}

pub fn render(report: &Report, errors: bool, full: bool) -> String {
    let mut output = String::new();
    for (index, call) in report.calls.iter().enumerate() {
        let _ = writeln!(
            output,
            "{}. {}  {}  {}  session {}  record {}  call {}",
            index + 1,
            call.timestamp,
            tool_label(&call.tool),
            outcome_label(call.outcome),
            call.session_id,
            call.record_id,
            call.call_id,
        );
        write_parent(&mut output, call.parent.as_ref());
        match (&call.arguments, call.arguments_bytes) {
            (Some(arguments), _) => write_value(&mut output, "arguments", arguments, full),
            (None, Some(bytes)) => {
                let _ = writeln!(output, "    arguments omitted: {bytes} bytes");
            }
            (None, None) => output.push_str("    no arguments recorded\n"),
        }
        match call.result.as_deref() {
            None => output.push_str("    no result recorded\n"),
            Some("") => output.push_str("    empty result\n"),
            Some(result) => write_value(&mut output, "result", result, full),
        }
        match call.failure.as_deref() {
            None => {}
            Some("") => output.push_str("    empty failure\n"),
            Some(failure) => write_value(&mut output, "failure", failure, full),
        }
        output.push('\n');
    }
    let call = if errors {
        "failed inner call"
    } else {
        "inner call"
    };
    write_summary(
        &mut output,
        call,
        report.calls.len(),
        report.total,
        &report.by_tool,
    );
    output.push_str(&crate::output::scope_line(&report.scope));
    output
}
