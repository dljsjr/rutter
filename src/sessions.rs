use crate::format::{self, Format};
use crate::output::{self, ScopeLine};
use crate::scope::{Scope, Source};
use crate::sessions_output;
use crate::summary::SessionSummary;
use crate::time::TimeRange;
use serde::{Serialize, Serializer};

#[derive(Serialize)]
struct Report {
    #[serde(serialize_with = "serialize_rows")]
    sessions: Vec<SessionSummary>,
    total: usize,
    scope: ScopeLine,
}

#[derive(Serialize)]
struct Row<'a> {
    session_id: &'a str,
    last_activity: &'a str,
    last_entry_id: &'a str,
    started: &'a str,
    cwd: &'a str,
    name: Option<&'a str>,
    user_messages: usize,
    assistant_messages: usize,
    first_user_snippet: Option<String>,
}

fn serialize_rows<S: Serializer>(
    rows: &[SessionSummary],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(rows.iter().map(|row| {
        Row {
            session_id: &row.session_id,
            last_activity: &row.last_activity,
            last_entry_id: &row.last_entry_id,
            started: &row.started,
            cwd: &row.cwd,
            name: row.name.as_deref(),
            user_messages: row.user_messages,
            assistant_messages: row.assistant_messages,
            first_user_snippet: row
                .first_user_text
                .as_deref()
                .map(|text| output::snippet(text, &[])),
        }
    }))
}

fn render_text(report: &Report) -> String {
    let mut rendered = sessions_output::render(&report.sessions, report.total);
    rendered.push_str(&output::scope_line(&report.scope));
    rendered
}

pub fn sessions(
    source: &Source,
    scope: &Scope,
    range: &TimeRange,
    limit: usize,
    format: Format,
) -> anyhow::Result<String> {
    let files = if scope.needs_nested() {
        crate::scope::discover_nested(source)?
    } else {
        crate::scope::discover(source)?
    };
    let selection = crate::scope::select(files, scope)?;
    let mut sessions = crate::summary::summaries(source.harness, &selection.files, range)?;
    let total = sessions.len();
    sessions.truncate(limit);
    let report = Report {
        sessions,
        total,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, &report, render_text)
}
