use crate::block::{Kind, TextBlock};
use crate::normalize::normalize;
use crate::scope::{Scope, Selection, Target};
use crate::time::TimeRange;
use std::fmt::Write;

fn first_match_position(text: &str, terms: &[String]) -> usize {
    if terms.is_empty() {
        return 0;
    }
    let normalized = normalize(text);
    let Some(first) = terms.iter().filter_map(|term| normalized.find(term)).min() else {
        return 0;
    };
    if text.is_ascii() {
        return first;
    }
    let ends: Vec<usize> = text
        .char_indices()
        .map(|(index, c)| index + c.len_utf8())
        .collect();
    let covers = |chars: usize| {
        chars
            .checked_sub(1)
            .and_then(|last| ends.get(last))
            .and_then(|end| text.get(..*end))
            .is_some_and(|prefix| normalize(prefix).len() > first)
    };
    let (mut low, mut high) = (1, ends.len());
    while low < high {
        let middle = low + (high - low) / 2;
        if covers(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    low.saturating_sub(1)
}

pub fn snippet(text: &str, terms: &[String]) -> String {
    let mut result = String::new();
    let mut whitespace = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !whitespace {
                result.push(' ');
            }
            whitespace = true;
        } else {
            result.push(c);
            whitespace = false;
        }
    }
    let position = first_match_position(&result, terms);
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

pub struct Hit<'a> {
    pub block: &'a TextBlock,
    pub score: f64,
    pub snippet: String,
}

pub fn render(
    hits: &[Hit],
    total: usize,
    searched: &[Kind],
    not_searched: &[(Kind, usize)],
) -> String {
    let mut output = String::new();
    for (index, hit) in hits.iter().enumerate() {
        let block = hit.block;
        let _ = writeln!(
            output,
            "{}. {}  {}  session {}  entry {}  score {:.2}\n    {}\n",
            index + 1,
            block.timestamp,
            block.kind,
            block.session_id,
            block.entry_id,
            hit.score,
            hit.snippet
        );
    }
    let kinds = searched
        .iter()
        .map(|kind| kind.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    if total == 0 {
        let _ = writeln!(output, "No matches in {kinds}.");
    } else if hits.len() < total {
        let _ = writeln!(
            output,
            "Showing {} of {} matches in {kinds}.",
            hits.len(),
            total
        );
    } else if total == 1 {
        let _ = writeln!(output, "1 match in {kinds}.");
    } else {
        let _ = writeln!(output, "{} matches in {kinds}.", total);
    }
    if !not_searched.is_empty() {
        let entries = not_searched
            .iter()
            .map(|(kind, count)| format!("{kind} {count}"))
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
    pub session: Option<String>,
    pub since: Option<String>,
    pub until: Option<String>,
    pub nested: bool,
    pub active_excluded: bool,
}

pub fn selection_scope_line(
    harness: crate::harness::Harness,
    selection: &Selection,
    scope: &Scope,
    range: &TimeRange,
) -> String {
    scope_line(&selection_scope(harness, selection, scope, range))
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
            Target::Project(project) => Some(project.path.to_string_lossy().into_owned()),
            _ => None,
        },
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
    let clauses = [
        ("project", &scope.project),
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
