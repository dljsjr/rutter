use crate::output::snippet;
use crate::summary::SessionSummary;
use serde::Serialize;
use std::fmt::Write;

#[derive(Serialize)]
pub struct SessionRow {
    session_id: String,
    last_activity: String,
    last_entry_id: String,
    started: String,
    cwd: String,
    name: Option<String>,
    user_messages: usize,
    assistant_messages: usize,
    first_user_snippet: Option<String>,
}

impl From<SessionSummary> for SessionRow {
    fn from(summary: SessionSummary) -> Self {
        Self {
            session_id: summary.session_id,
            last_activity: summary.last_activity,
            last_entry_id: summary.last_entry_id,
            started: summary.started,
            cwd: summary.cwd,
            name: summary.name,
            user_messages: summary.user_messages,
            assistant_messages: summary.assistant_messages,
            first_user_snippet: summary
                .first_user_text
                .as_deref()
                .map(|text| snippet(text, None)),
        }
    }
}

pub fn render(rows: &[SessionRow], total: usize) -> String {
    let mut output = String::new();
    for (index, row) in rows.iter().enumerate() {
        let _ = writeln!(
            output,
            "{}. {}  session {}  last entry {}\n    started {}  cwd {}  user {}  assistant {}",
            index + 1,
            row.last_activity,
            row.session_id,
            row.last_entry_id,
            row.started,
            row.cwd,
            row.user_messages,
            row.assistant_messages
        );
        if let Some(name) = &row.name {
            let _ = writeln!(output, "    name: {name}");
        }
        let line = row
            .first_user_snippet
            .as_deref()
            .unwrap_or("[No user message.]");
        let _ = writeln!(output, "    {line}\n");
    }
    if rows.len() < total {
        let _ = writeln!(
            output,
            "Showing {} of {total} sessions with entries.",
            rows.len()
        );
    } else if total == 0 {
        output.push_str("No sessions with entries.\n");
    } else if total == 1 {
        output.push_str("1 session with entries.\n");
    } else {
        let _ = writeln!(output, "{total} sessions with entries.");
    }
    output
}
