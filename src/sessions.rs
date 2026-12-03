use crate::error::Error;
use crate::format::{self, Format};
use crate::output::{self, ScopeLine};
use crate::scope::{Scope, Source};
use crate::sessions_output::{self, SessionRow};
use crate::time::TimeRange;
use serde::Serialize;

#[derive(Serialize)]
struct Report {
    sessions: Vec<SessionRow>,
    total: usize,
    scope: ScopeLine,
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
) -> Result<String, Error> {
    let files = if scope.needs_nested() {
        crate::scope::discover_nested(source)?
    } else {
        crate::scope::discover(source)?
    };
    let selection = crate::scope::select(source.harness, files, scope)?;
    let summaries = crate::summary::summaries(source.harness, &selection.files, range)?;
    let total = summaries.len();
    let sessions = summaries
        .into_iter()
        .take(limit)
        .map(SessionRow::from)
        .collect();
    let report = Report {
        sessions,
        total,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, 1, &report, render_text)
}
