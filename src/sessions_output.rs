use crate::output::snippet;
use crate::summary::SessionSummary;
use std::fmt::Write;

pub fn render(rows: &[SessionSummary], total: usize) -> String {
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
        let line = match &row.first_user_text {
            Some(text) => snippet(text, &[]),
            None => "[No user message.]".to_owned(),
        };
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
