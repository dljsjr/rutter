use std::fmt::{self, Write};

use serde::Serialize;

use crate::output::ScopeLine;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Outcome {
    Error,
    Ok,
    None,
}

#[derive(Serialize)]
pub(crate) struct CallRow {
    pub session_id: String,
    pub entry_id: String,
    pub timestamp: String,
    pub tool: String,
    pub outcome: Outcome,
    pub result_entry_id: Option<String>,
    pub arguments: String,
    pub output: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct Report {
    pub calls: Vec<CallRow>,
    pub total: usize,
    pub by_tool: Vec<ToolCount>,
    pub scope: ScopeLine,
}

#[derive(Serialize)]
pub(crate) struct ToolCount {
    pub tool: String,
    pub count: usize,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Error => "error",
            Self::Ok => "ok",
            Self::None => "none",
        })
    }
}

pub(crate) fn ends_snippet(text: &str) -> String {
    let (collapsed, _) = crate::output::collapse_whitespace(text, None);
    let count = collapsed.chars().count();
    if count <= 160 {
        return collapsed;
    }
    let mut snippet: String = collapsed.chars().take(80).collect();
    snippet.push('…');
    snippet.extend(collapsed.chars().skip(count - 80));
    snippet
}

fn tool_label(name: &str) -> &str {
    if name.is_empty() { "\"\"" } else { name }
}

pub(crate) fn render(report: &Report, errors: bool) -> String {
    let mut output = String::new();
    for (index, call) in report.calls.iter().enumerate() {
        let _ = writeln!(
            output,
            "{}. {}  {}  {}  session {}  entry {}\n    {}",
            index + 1,
            call.timestamp,
            tool_label(&call.tool),
            call.outcome,
            call.session_id,
            call.entry_id,
            call.arguments,
        );
        if let (Some(entry), Some(text)) = (&call.result_entry_id, &call.output) {
            let _ = writeln!(output, "    result {entry}: {text}\n");
        } else {
            output.push_str("    no result\n\n");
        }
    }
    let call = if errors { "failed call" } else { "call" };
    let total = report.total;
    let shown = report.calls.len();
    if total == 0 {
        let _ = writeln!(output, "No {call}s.");
    } else if shown < total {
        let _ = writeln!(output, "Showing {shown} of {total} {call}s.");
    } else if total == 1 {
        let _ = writeln!(output, "1 {call}.");
    } else {
        let _ = writeln!(output, "{total} {call}s.");
    }
    if !report.by_tool.is_empty() {
        let counts = report
            .by_tool
            .iter()
            .map(|row| format!("{} {}", tool_label(&row.tool), row.count))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(output, "By tool: {counts}.");
    }
    output.push_str(&crate::output::scope_line(&report.scope));
    output
}
