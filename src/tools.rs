pub mod inner;

use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;
use regex::Regex;

use crate::error::{Error, UsageError};
use crate::format::{self, Format};
use crate::harness::{Block, Harness, Row, Tool};
use crate::scope::{self, Scope, Selection, SessionFile, Source};
use crate::time::TimeRange;
use crate::tools_output::{self, CallRow, Outcome, Report, ToolCount};
use crate::{output, query};

pub use inner::inner_tools;

#[derive(Clone, Debug)]
pub struct ToolPattern(Regex);

impl ToolPattern {
    pub fn parse(pattern: &str) -> Result<Self, UsageError> {
        scope::glob_regex(pattern, true)
            .map(Self)
            .map_err(|source| UsageError::InvalidToolPattern {
                pattern: pattern.to_owned(),
                source,
            })
    }

    fn matches(&self, tool: &str) -> bool {
        self.0.is_match(tool)
    }
}

pub struct Filters<'a> {
    pub errors: bool,
    pub tool: Option<&'a ToolPattern>,
    pub call: Option<&'a Regex>,
    pub result: Option<&'a Regex>,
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
    id: String,
    at: Coordinate,
    timestamp: String,
    tool: String,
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
) -> Result<Vec<Call>, Error> {
    let mut calls = Vec::new();
    let mut results = HashMap::new();
    harness.read(&file.path, |row| {
        let Row::Block(block) = row else { return };
        match block.tool {
            Some(Tool::Call { id, name })
                if range.contains(block.timestamp)
                    && filters.tool.is_none_or(|tool| tool.matches(name))
                    && filters.call.is_none_or(|regex| regex.is_match(block.text)) =>
            {
                calls.push(Call {
                    id: id.to_owned(),
                    at: Coordinate::of(&block),
                    timestamp: block.timestamp.to_owned(),
                    tool: name.to_owned(),
                    result: None,
                });
            }
            Some(Tool::Result { call_id, error }) => {
                let result = results
                    .entry(call_id.to_owned())
                    .or_insert_with(|| Results {
                        quote: Coordinate::of(&block),
                        matched: false,
                        error,
                    });
                result.error |= error;
                if !result.matched
                    && filters
                        .result
                        .is_some_and(|regex| regex.is_match(block.text))
                {
                    result.quote = Coordinate::of(&block);
                    result.matched = true;
                }
            }
            _ => {}
        }
    })?;
    Ok(calls
        .into_iter()
        .filter_map(|mut call| {
            let result = results.get(&call.id);
            if filters.errors && !result.is_some_and(|result| result.error) {
                return None;
            }
            if filters.result.is_some() && !result.is_some_and(|result| result.matched) {
                return None;
            }
            call.result = result.cloned();
            Some(call)
        })
        .collect())
}

fn arguments(text: &str, tool: &str, regex: Option<&Regex>, full: bool) -> String {
    let arguments = text
        .strip_prefix(tool)
        .and_then(|suffix| suffix.strip_prefix(' '))
        .unwrap_or_default();
    if full {
        return arguments.to_owned();
    }
    let anchor = regex
        .and_then(|regex| query::first_match(regex, text))
        .map(|index| {
            let prefix_chars = text[..text.len() - arguments.len()].chars().count();
            index.saturating_sub(prefix_chars)
        });
    output::snippet(arguments, anchor)
}

#[derive(Clone, Copy)]
enum Excerpt<'a> {
    Full,
    Ends,
    Match(&'a Regex),
}

impl<'a> Excerpt<'a> {
    fn new(regex: Option<&'a Regex>, full: bool) -> Self {
        match regex {
            _ if full => Self::Full,
            Some(regex) => Self::Match(regex),
            None => Self::Ends,
        }
    }

    fn of(self, text: &str) -> String {
        match self {
            Self::Full => text.to_owned(),
            Self::Ends => tools_output::ends_snippet(text),
            Self::Match(regex) => match_snippet(text, regex),
        }
    }
}

fn match_snippet(text: &str, regex: &Regex) -> String {
    match query::first_match(regex, text) {
        Some(anchor) => output::snippet(text, Some(anchor)),
        None => tools_output::ends_snippet(text),
    }
}

struct ResultText<'a> {
    quote: &'a Coordinate,
    captured: Option<(String, String)>,
}

impl ResultText<'_> {
    fn capture(&mut self, block: &Block<'_>, excerpt: Excerpt<'_>) {
        match excerpt {
            Excerpt::Match(regex) => {
                if self.quote.key() == (block.entry_id, block.ordinal) {
                    self.captured =
                        Some((block.entry_id.to_owned(), match_snippet(block.text, regex)));
                }
            }
            Excerpt::Full | Excerpt::Ends => {
                if let Some((_, text)) = &mut self.captured {
                    text.push_str("\n\n");
                    text.push_str(block.text);
                } else {
                    self.captured = Some((block.entry_id.to_owned(), block.text.to_owned()));
                }
            }
        }
    }

    fn text(&self, excerpt: Excerpt<'_>) -> Option<(String, String)> {
        let (entry_id, text) = self.captured.clone()?;
        Some(match excerpt {
            Excerpt::Ends => (entry_id, tools_output::ends_snippet(&text)),
            Excerpt::Full | Excerpt::Match(_) => (entry_id, text),
        })
    }
}

fn read_file_calls(
    harness: Harness,
    file: &SessionFile,
    calls: Vec<(usize, &Call)>,
    filters: &Filters<'_>,
    full: bool,
) -> Result<Vec<(usize, CallRow)>, Error> {
    let excerpt = Excerpt::new(filters.result, full);
    let mut wanted_calls = HashMap::new();
    let mut wanted_results = HashMap::new();
    let mut kept_arguments = HashMap::new();
    for (_, call) in &calls {
        wanted_calls.insert(call.at.key(), *call);
        if let Some(result) = &call.result {
            wanted_results.insert(
                call.id.as_str(),
                ResultText {
                    quote: &result.quote,
                    captured: None,
                },
            );
        }
    }
    harness.read(&file.path, |row| {
        let Row::Block(block) = row else { return };
        match block.tool {
            Some(Tool::Call { .. }) => {
                if let Some(call) = wanted_calls.get(&(block.entry_id, block.ordinal)) {
                    kept_arguments.insert(
                        call.at.key(),
                        arguments(block.text, &call.tool, filters.call, full),
                    );
                }
            }
            Some(Tool::Result { call_id, .. }) => {
                if let Some(result) = wanted_results.get_mut(call_id) {
                    result.capture(&block, excerpt);
                }
            }
            None => {}
        }
    })?;
    // Like search, leave out rows whose text vanished between the two reads.
    Ok(calls
        .into_iter()
        .filter_map(|(index, call)| {
            let arguments = kept_arguments.remove(&call.at.key())?;
            let (result_entry_id, result) = if call.result.is_some() {
                let (entry_id, text) = wanted_results.get(call.id.as_str())?.text(excerpt)?;
                (Some(entry_id), Some(text))
            } else {
                (None, None)
            };
            Some((
                index,
                CallRow {
                    session_id: file.session_id.clone(),
                    entry_id: call.at.entry_id.clone(),
                    call_id: call.id.clone(),
                    timestamp: call.timestamp.clone(),
                    tool: call.tool.clone(),
                    outcome: call.outcome(),
                    result_entry_id,
                    arguments,
                    result,
                },
            ))
        })
        .collect())
}

/// Reads the files in parallel and keeps each call with the index of its file,
/// in the order of the files and, within a file, of its reader.
fn scan_files<C: Send>(
    files: &[SessionFile],
    scan: impl Fn(&SessionFile) -> Result<Vec<C>, Error> + Sync,
) -> Result<Vec<(usize, C)>, Error> {
    let groups: Vec<_> = files.par_iter().map(&scan).collect();
    let mut calls = Vec::new();
    for (file_index, group) in groups.into_iter().enumerate() {
        calls.extend(group?.into_iter().map(|call| (file_index, call)));
    }
    Ok(calls)
}

/// Reads the files of the calls again, one time each, and returns their rows in
/// the order of the calls.
fn read_again<C: Sync, R: Send>(
    files: &[SessionFile],
    calls: &[(usize, C)],
    read: impl Fn(&SessionFile, Vec<(usize, &C)>) -> Result<Vec<(usize, R)>, Error> + Sync,
) -> Result<Vec<R>, Error> {
    let mut by_file = BTreeMap::<_, Vec<_>>::new();
    for (index, (file_index, call)) in calls.iter().enumerate() {
        by_file.entry(*file_index).or_default().push((index, call));
    }
    let groups: Vec<_> = by_file
        .into_par_iter()
        .map(|(file_index, calls)| read(&files[file_index], calls))
        .collect();
    let mut rows = Vec::new();
    for group in groups {
        rows.extend(group?);
    }
    rows.sort_unstable_by_key(|(index, _)| *index);
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

fn count_by_tool<'a>(tools: impl Iterator<Item = &'a str>) -> Vec<ToolCount> {
    let mut counts = HashMap::new();
    for tool in tools {
        *counts.entry(tool).or_insert(0) += 1;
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

fn select(source: &Source, scope: &Scope) -> Result<Selection, Error> {
    let files = if scope.needs_nested() {
        scope::discover_nested(source)?
    } else {
        scope::discover(source)?
    };
    scope::select(source.harness, files, scope)
}

pub fn tools(
    source: &Source,
    scope: &Scope,
    range: &TimeRange,
    filters: Filters<'_>,
    limit: usize,
    full: bool,
    format: Format,
) -> Result<String, Error> {
    let selection = select(source, scope)?;
    let files = &selection.files;
    let mut calls = scan_files(files, |file| {
        scan_file(source.harness, file, range, &filters)
    })?;
    calls.sort_unstable_by(|(a_file, a), (b_file, b)| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| files[*a_file].session_id.cmp(&files[*b_file].session_id))
            .then_with(|| a.at.entry_id.cmp(&b.at.entry_id))
            .then_with(|| a.at.ordinal.cmp(&b.at.ordinal))
    });
    let total = calls.len();
    let by_tool = count_by_tool(calls.iter().map(|(_, call)| call.tool.as_str()));
    calls.truncate(limit);
    let report = Report {
        calls: read_again(files, &calls, |file, calls| {
            read_file_calls(source.harness, file, calls, &filters, full)
        })?,
        total,
        by_tool,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, 2, &report, |report| {
        tools_output::render(report, filters.errors, full)
    })
}
