pub mod inner;

use std::fmt::{self, Write};

use serde::Serialize;

use crate::output::ScopeLine;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Error,
    Ok,
    None,
}

#[derive(Serialize)]
pub struct CallRow {
    pub session_id: String,
    pub entry_id: String,
    pub call_id: String,
    pub timestamp: String,
    pub tool: String,
    pub outcome: Outcome,
    pub result_entry_id: Option<String>,
    pub arguments: String,
    pub result: Option<String>,
}

#[derive(Serialize)]
pub struct Report {
    pub calls: Vec<CallRow>,
    pub total: usize,
    pub by_tool: Vec<ToolCount>,
    pub scope: ScopeLine,
}

#[derive(Serialize)]
pub struct ToolCount {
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

pub fn ends_snippet(text: &str) -> String {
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

fn write_indented(output: &mut String, indent: &str, text: &str) {
    for line in text.split_inclusive('\n') {
        if line != "\n" && line != "\r\n" {
            output.push_str(indent);
        }
        output.push_str(line);
    }
    if !text.ends_with('\n') {
        output.push('\n');
    }
}

pub fn render(report: &Report, errors: bool, full: bool) -> String {
    let mut output = String::new();
    for (index, call) in report.calls.iter().enumerate() {
        let _ = writeln!(
            output,
            "{}. {}  {}  {}  session {}  entry {}  call {}",
            index + 1,
            call.timestamp,
            tool_label(&call.tool),
            call.outcome,
            call.session_id,
            call.entry_id,
            call.call_id,
        );
        if full {
            write_indented(&mut output, "    ", &call.arguments);
        } else {
            let _ = writeln!(output, "    {}", call.arguments);
        }
        if let (Some(entry), Some(text)) = (&call.result_entry_id, &call.result) {
            if full {
                let _ = writeln!(output, "    result {entry}:");
                write_indented(&mut output, "    ", text);
            } else {
                let _ = writeln!(output, "    result {entry}: {text}");
            }
        } else {
            output.push_str("    no result\n");
        }
        output.push('\n');
    }
    let call = if errors { "failed call" } else { "call" };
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

fn write_summary(
    output: &mut String,
    call: &str,
    shown: usize,
    total: usize,
    by_tool: &[ToolCount],
) {
    if total == 0 {
        let _ = writeln!(output, "No {call}s.");
    } else if shown < total {
        let _ = writeln!(output, "Showing {shown} of {total} {call}s.");
    } else if total == 1 {
        let _ = writeln!(output, "1 {call}.");
    } else {
        let _ = writeln!(output, "{total} {call}s.");
    }
    if !by_tool.is_empty() {
        let counts = by_tool
            .iter()
            .map(|row| format!("{} {}", tool_label(&row.tool), row.count))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(output, "By tool: {counts}.");
    }
}
