use crate::block::Kind;
use crate::scope::{Scope, Selection, Target};
use crate::time::TimeRange;
use std::fmt::Write;

pub(crate) fn collapse_whitespace(text: &str, anchor: Option<usize>) -> (String, usize) {
    let mut result = String::new();
    let mut whitespace = false;
    let mut emitted = 0;
    let mut position = 0usize;
    for (index, c) in text.chars().enumerate() {
        if Some(index) == anchor {
            position = emitted;
        }
        if c.is_whitespace() {
            if !whitespace {
                result.push(' ');
                emitted += 1;
            }
            whitespace = true;
        } else {
            result.push(c);
            emitted += 1;
            whitespace = false;
        }
    }
    (result, position)
}

pub fn snippet(text: &str, anchor: Option<usize>) -> String {
    let (result, position) = collapse_whitespace(text, anchor);
    let start = position.saturating_sub(60);
    let count = result.chars().count();
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.extend(result.chars().skip(start).take(160));
    if count.saturating_sub(start) > 160 {
        snippet.push('…');
    }
    snippet
}

#[derive(serde::Serialize)]
pub struct Hit {
    session_id: String,
    entry_id: String,
    timestamp: String,
    kind: Kind,
    score: Option<f64>,
    snippet: String,
}

impl Hit {
    pub fn new(
        session_id: &str,
        entry_id: &str,
        timestamp: &str,
        kind: Kind,
        score: Option<f64>,
        snippet: String,
    ) -> Self {
        Self {
            session_id: session_id.to_owned(),
            entry_id: entry_id.to_owned(),
            timestamp: timestamp.to_owned(),
            kind,
            score: score.map(|score| format!("{score:.2}").parse().unwrap_or(score)),
            snippet,
        }
    }
}

#[derive(serde::Serialize)]
pub struct NotSearched {
    pub kind: Kind,
    pub count: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum ResultKind {
    Match,
    ScoredCandidate,
}

pub fn render(
    hits: &[Hit],
    total: usize,
    searched: &[Kind],
    not_searched: &[NotSearched],
) -> String {
    render_results(hits, total, searched, not_searched, ResultKind::Match)
}

pub(crate) fn render_results(
    hits: &[Hit],
    total: usize,
    searched: &[Kind],
    not_searched: &[NotSearched],
    result_kind: ResultKind,
) -> String {
    let mut output = String::new();
    for (index, hit) in hits.iter().enumerate() {
        let _ = write!(
            output,
            "{}. {}  {}  session {}  entry {}",
            index + 1,
            hit.timestamp,
            hit.kind,
            hit.session_id,
            hit.entry_id,
        );
        if let Some(score) = hit.score {
            let _ = write!(output, "  score {score:.2}");
        }
        let _ = writeln!(output, "\n    {}\n", hit.snippet);
    }
    let kinds = searched
        .iter()
        .map(|kind| kind.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let (singular, plural) = match result_kind {
        ResultKind::Match => ("match", "matches"),
        ResultKind::ScoredCandidate => ("scored candidate", "scored candidates"),
    };
    if total == 0 {
        let _ = writeln!(output, "No {plural} in {kinds}.");
    } else if hits.len() < total {
        let _ = writeln!(
            output,
            "Showing {} of {total} {plural} in {kinds}.",
            hits.len()
        );
    } else if total == 1 {
        let _ = writeln!(output, "1 {singular} in {kinds}.");
    } else {
        let _ = writeln!(output, "{total} {plural} in {kinds}.");
    }
    if !not_searched.is_empty() {
        let entries = not_searched
            .iter()
            .map(|NotSearched { kind, count }| format!("{kind} {count}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(output, "Not searched: {entries}.");
    }
    output
}

#[derive(serde::Serialize)]
pub struct ScopeLine {
    pub sessions: usize,
    pub harness: crate::harness::Harness,
    pub project: Option<String>,
    pub exclude_projects: Vec<String>,
    pub session: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub nested: bool,
    pub active_excluded: bool,
}

pub fn selection_scope(
    harness: crate::harness::Harness,
    selection: &Selection,
    scope: &Scope,
    range: &TimeRange,
) -> ScopeLine {
    ScopeLine {
        sessions: selection.files.len(),
        harness,
        project: match &scope.target {
            Target::Project(project) => Some(project.path().to_string_lossy().into_owned()),
            _ => None,
        },
        exclude_projects: scope
            .exclude_projects
            .iter()
            .map(|project| project.path().to_string_lossy().into_owned())
            .collect(),
        session: match &scope.target {
            Target::Session(id) => Some(id.clone()),
            _ => None,
        },
        since: range.since.as_ref().map(ToString::to_string),
        until: range.until.as_ref().map(ToString::to_string),
        nested: scope.nested,
        active_excluded: selection.active_excluded,
    }
}

pub fn scope_line(scope: &ScopeLine) -> String {
    let mut line = if scope.sessions == 1 {
        "Scope: 1 session".to_owned()
    } else {
        format!("Scope: {} sessions", scope.sessions)
    };
    let _ = write!(line, "; harness {}", scope.harness);
    if let Some(project) = &scope.project {
        let _ = write!(line, "; project {project}");
    }
    if !scope.exclude_projects.is_empty() {
        let _ = write!(line, "; excluding {}", scope.exclude_projects.join(", "));
    }
    let clauses = [
        ("session", &scope.session),
        ("since", &scope.since),
        ("until", &scope.until),
    ];
    for (name, value) in clauses {
        if let Some(value) = value {
            let _ = write!(line, "; {name} {value}");
        }
    }
    if scope.nested {
        line.push_str("; nested sessions included");
    }
    if scope.active_excluded {
        line.push_str("; active session excluded");
    }
    line.push_str(".\n");
    line
}
