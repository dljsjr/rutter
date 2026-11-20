use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;
use regex::{Regex, RegexBuilder};

use crate::format::{self, Format};
use crate::harness::{Block, Harness, Row, Tool};
use crate::query::{self, Query};
use crate::scope::{self, Scope, SessionFile, Source};
use crate::time::TimeRange;
use crate::tools_output::{self, CallRow, Outcome, Report, ToolCount};
use crate::{normalize, output, rank};

#[derive(Clone, Debug)]
pub struct ToolPattern(Regex);

impl ToolPattern {
    pub fn parse(pattern: &str) -> Result<Self, String> {
        let glob = regex::escape(pattern)
            .replace(r"\*", ".*")
            .replace(r"\?", ".");
        RegexBuilder::new(&format!(r"\A{glob}\z"))
            .case_insensitive(true)
            .dot_matches_new_line(true)
            .build()
            .map(Self)
            .map_err(|error| error.to_string())
    }

    fn matches(&self, tool: &str) -> bool {
        self.0.is_match(tool)
    }
}

pub struct Filters<'a> {
    pub errors: bool,
    pub tool: Option<&'a ToolPattern>,
    pub query: Option<&'a Query>,
}

enum TextMatcher<'a> {
    None,
    Keyword(rank::Matcher<'a>),
    Regex(&'a Regex),
}

impl<'a> TextMatcher<'a> {
    fn new(query: Option<&'a Query>) -> Self {
        match query {
            Some(Query::Keyword(terms)) => Self::Keyword(rank::Matcher::new(terms)),
            Some(Query::Regex(regex)) => Self::Regex(regex),
            None => Self::None,
        }
    }

    fn matches(&self, text: &str) -> bool {
        match self {
            Self::None => false,
            Self::Keyword(matcher) => matcher.holds_every_term(&normalize::normalize(text)),
            Self::Regex(regex) => regex.find(text).is_some(),
        }
    }

    fn first_match(&self, text: &str) -> Option<usize> {
        match self {
            Self::None => None,
            Self::Keyword(matcher) => rank::first_match(matcher, text),
            Self::Regex(regex) => query::first_match(regex, text),
        }
    }
}

#[derive(Clone)]
struct Coordinate {
    entry_id: String,
    ordinal: u32,
}

impl Coordinate {
    fn of(block: &Block<'_>) -> Self {
        Self {
            entry_id: block.entry_id.to_owned(),
            ordinal: block.ordinal,
        }
    }

    fn key(&self) -> (&str, u32) {
        (&self.entry_id, self.ordinal)
    }
}

struct Call {
    at: Coordinate,
    timestamp: String,
    tool: String,
    matched: bool,
    result: Option<Results>,
}

#[derive(Clone)]
struct Results {
    quote: Coordinate,
    matched: bool,
    error: bool,
}

impl Call {
    fn outcome(&self) -> Outcome {
        match self.result.as_ref() {
            Some(result) if result.error => Outcome::Error,
            Some(_) => Outcome::Ok,
            None => Outcome::None,
        }
    }
}

fn scan_file(
    harness: Harness,
    file: &SessionFile,
    range: &TimeRange,
    filters: &Filters<'_>,
    matcher: &TextMatcher<'_>,
) -> anyhow::Result<Vec<Call>> {
    let mut calls = Vec::new();
    let mut results = HashMap::new();
    harness.read(&file.path, |row| {
        let Row::Block(block) = row else { return };
        match block.tool {
            Some(Tool::Call { id, name })
                if range.contains(block.timestamp)
                    && filters.tool.is_none_or(|tool| tool.matches(name)) =>
            {
                calls.push((
                    id.to_owned(),
                    Call {
                        at: Coordinate::of(&block),
                        timestamp: block.timestamp.to_owned(),
                        tool: name.to_owned(),
                        matched: matcher.matches(block.text),
                        result: None,
                    },
                ));
            }
            Some(Tool::Result { call_id, error }) => {
                let matched = matcher.matches(block.text);
                let result = results
                    .entry(call_id.to_owned())
                    .or_insert_with(|| Results {
                        quote: Coordinate::of(&block),
                        matched,
                        error,
                    });
                result.error |= error;
                if matched && !result.matched {
                    result.quote = Coordinate::of(&block);
                    result.matched = true;
                }
            }
            _ => {}
        }
    })?;
    Ok(calls
        .into_iter()
        .filter_map(|(id, mut call)| {
            let result = results.get(&id);
            if filters.errors && !result.is_some_and(|result| result.error) {
                return None;
            }
            if filters.query.is_some()
                && !call.matched
                && !result.is_some_and(|result| result.matched)
            {
                return None;
            }
            call.result = result.cloned();
            Some(call)
        })
        .collect())
}

struct Quotation<'a> {
    at: &'a Coordinate,
    tool: Option<&'a str>,
    matched: bool,
}

impl Quotation<'_> {
    fn snippet(&self, text: &str, matcher: &TextMatcher<'_>) -> String {
        let anchor = if self.matched {
            matcher.first_match(text)
        } else {
            None
        };
        if let Some(tool) = self.tool {
            let arguments = text
                .strip_prefix(tool)
                .and_then(|suffix| suffix.strip_prefix(' '))
                .unwrap_or_default();
            let anchor = anchor.map(|index| {
                let prefix_chars = text[..text.len() - arguments.len()].chars().count();
                index.saturating_sub(prefix_chars)
            });
            output::snippet(arguments, anchor)
        } else if anchor.is_some() {
            output::snippet(text, anchor)
        } else {
            tools_output::ends_snippet(text)
        }
    }
}

fn read_file_snippets(
    harness: Harness,
    file: &SessionFile,
    calls: Vec<(usize, &Call)>,
    matcher: &TextMatcher<'_>,
) -> anyhow::Result<Vec<(usize, CallRow)>> {
    let mut wanted = HashMap::new();
    for (_, call) in &calls {
        wanted.insert(
            call.at.key(),
            Quotation {
                at: &call.at,
                tool: Some(&call.tool),
                matched: call.matched,
            },
        );
        if let Some(result) = &call.result {
            wanted.insert(
                result.quote.key(),
                Quotation {
                    at: &result.quote,
                    tool: None,
                    matched: result.matched,
                },
            );
        }
    }
    let mut snippets = HashMap::new();
    harness.read(&file.path, |row| {
        if let Row::Block(block) = row
            && let Some(quote) = wanted.get(&(block.entry_id, block.ordinal))
        {
            snippets.insert(quote.at.key(), quote.snippet(block.text, matcher));
        }
    })?;
    // Like search, leave out rows whose text vanished between the two reads.
    Ok(calls
        .into_iter()
        .filter_map(|(index, call)| {
            let snippet = |at: &Coordinate| snippets.get(&at.key()).cloned();
            let arguments = snippet(&call.at)?;
            let (result_entry_id, output) = match &call.result {
                Some(result) => (
                    Some(result.quote.entry_id.clone()),
                    Some(snippet(&result.quote)?),
                ),
                None => (None, None),
            };
            Some((
                index,
                CallRow {
                    session_id: file.session_id.clone(),
                    entry_id: call.at.entry_id.clone(),
                    timestamp: call.timestamp.clone(),
                    tool: call.tool.clone(),
                    outcome: call.outcome(),
                    result_entry_id,
                    arguments,
                    output,
                },
            ))
        })
        .collect())
}

fn read_snippets(
    harness: Harness,
    files: &[SessionFile],
    calls: &[(usize, Call)],
    matcher: &TextMatcher<'_>,
) -> anyhow::Result<Vec<CallRow>> {
    let mut by_file = BTreeMap::<_, Vec<_>>::new();
    for (index, (file_index, call)) in calls.iter().enumerate() {
        by_file.entry(*file_index).or_default().push((index, call));
    }
    let groups: Vec<_> = by_file
        .into_par_iter()
        .map(|(file_index, calls)| read_file_snippets(harness, &files[file_index], calls, matcher))
        .collect();
    let mut rows = Vec::new();
    for group in groups {
        rows.extend(group?);
    }
    rows.sort_unstable_by_key(|(index, _)| *index);
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

fn count_by_tool(calls: &[(usize, Call)]) -> Vec<ToolCount> {
    let mut counts = HashMap::new();
    for (_, call) in calls {
        *counts.entry(call.tool.as_str()).or_insert(0) += 1;
    }
    let mut counts: Vec<_> = counts
        .into_iter()
        .map(|(tool, count)| ToolCount {
            tool: tool.to_owned(),
            count,
        })
        .collect();
    counts.sort_unstable_by(|a, b| b.count.cmp(&a.count).then_with(|| a.tool.cmp(&b.tool)));
    counts
}

pub fn tools(
    source: &Source,
    scope: &Scope,
    range: &TimeRange,
    filters: Filters<'_>,
    limit: usize,
    format: Format,
) -> anyhow::Result<String> {
    let files = if scope.needs_nested() {
        scope::discover_nested(source)?
    } else {
        scope::discover(source)?
    };
    let selection = scope::select(files, scope)?;
    let files = &selection.files;
    let matcher = TextMatcher::new(filters.query);
    let groups: Vec<_> = files
        .par_iter()
        .map(|file| scan_file(source.harness, file, range, &filters, &matcher))
        .collect();
    let mut calls = Vec::new();
    for (file_index, group) in groups.into_iter().enumerate() {
        calls.extend(group?.into_iter().map(|call| (file_index, call)));
    }
    calls.sort_unstable_by(|(a_file, a), (b_file, b)| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| files[*a_file].session_id.cmp(&files[*b_file].session_id))
            .then_with(|| a.at.entry_id.cmp(&b.at.entry_id))
            .then_with(|| a.at.ordinal.cmp(&b.at.ordinal))
    });
    let total = calls.len();
    let by_tool = count_by_tool(&calls);
    calls.truncate(limit);
    let report = Report {
        calls: read_snippets(source.harness, files, &calls, &matcher)?,
        total,
        by_tool,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, &report, |report| {
        tools_output::render(report, filters.errors)
    })
}
