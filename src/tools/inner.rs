use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;

use super::{Filters, arguments, count_by_tool, select};
use crate::error::Error;
use crate::format::{self, Format};
use crate::harness::{Harness, InnerArguments, InnerCall, InnerOutcome};
use crate::scope::{Scope, SessionFile, Source};
use crate::time::TimeRange;
use crate::tools_output::inner::{CallRow, ParentRow, Report};
use crate::{output, tools_output};

/// The first read keeps only what orders, counts and finds a call again.
struct Coordinate {
    record_id: String,
    call_id: String,
    timestamp: String,
    tool: String,
}

/// The text that `--call` matches, in the form of an ordinary tool call.
fn call_text<'a>(tool: &'a str, arguments: InnerArguments<'_>) -> Cow<'a, str> {
    match arguments {
        InnerArguments::Recorded(arguments) => Cow::Owned(format!("{tool} {arguments}")),
        InnerArguments::Omitted { .. } | InnerArguments::Missing => Cow::Borrowed(tool),
    }
}

fn matches(call: &InnerCall<'_>, range: &TimeRange, filters: &Filters<'_>) -> bool {
    range.contains(call.timestamp)
        && (!filters.errors || call.outcome == InnerOutcome::Error)
        && filters.tool.is_none_or(|tool| tool.matches(call.tool))
        && filters
            .call
            .is_none_or(|regex| regex.is_match(&call_text(call.tool, call.arguments)))
        && filters
            .result
            .is_none_or(|regex| call.failure.is_some_and(|text| regex.is_match(text)))
}

fn scan_file(
    harness: Harness,
    file: &SessionFile,
    range: &TimeRange,
    filters: &Filters<'_>,
) -> Result<Vec<Coordinate>, Error> {
    let mut calls = Vec::new();
    harness.read_inner(&file.path, |call| {
        if !matches(&call, range, filters) {
            return;
        }
        calls.push(Coordinate {
            record_id: call.record_id.to_owned(),
            call_id: call.call_id.to_owned(),
            timestamp: call.timestamp.to_owned(),
            tool: call.tool.to_owned(),
        });
    })?;
    Ok(calls)
}

fn call_row(session_id: &str, call: &InnerCall<'_>, full: bool) -> CallRow {
    let (arguments, arguments_bytes) = match call.arguments {
        InnerArguments::Recorded(_) => {
            let text = call_text(call.tool, call.arguments);
            (Some(arguments(&text, call.tool, None, full)), None)
        }
        InnerArguments::Omitted { bytes } => (None, Some(bytes)),
        InnerArguments::Missing => (None, None),
    };
    let excerpt = |text: &str| {
        if full {
            text.to_owned()
        } else {
            tools_output::ends_snippet(text)
        }
    };
    CallRow {
        session_id: session_id.to_owned(),
        record_id: call.record_id.to_owned(),
        call_id: call.call_id.to_owned(),
        timestamp: call.timestamp.to_owned(),
        tool: call.tool.to_owned(),
        outcome: call.outcome,
        parent: call.parent.as_ref().map(|parent| ParentRow {
            call_id: parent.call_id.to_owned(),
            entry_id: parent.entry_id.to_owned(),
            attribution: parent.attribution,
        }),
        arguments,
        arguments_bytes,
        result: call.result.map(excerpt),
        failure: call.failure.map(excerpt),
    }
}

fn read_file_rows(
    harness: Harness,
    file: &SessionFile,
    calls: Vec<(usize, &Coordinate)>,
    full: bool,
) -> Result<Vec<(usize, CallRow)>, Error> {
    let wanted: HashMap<_, _> = calls
        .iter()
        .map(|(index, call)| ((call.record_id.as_str(), call.call_id.as_str()), *index))
        .collect();
    let mut rows = Vec::new();
    harness.read_inner(&file.path, |call| {
        if let Some(index) = wanted.get(&(call.record_id, call.call_id)) {
            rows.push((*index, call_row(&file.session_id, &call, full)));
        }
    })?;
    Ok(rows)
}

fn read_rows(
    harness: Harness,
    files: &[SessionFile],
    calls: &[(usize, Coordinate)],
    full: bool,
) -> Result<Vec<CallRow>, Error> {
    let mut by_file = BTreeMap::<_, Vec<_>>::new();
    for (index, (file_index, call)) in calls.iter().enumerate() {
        by_file.entry(*file_index).or_default().push((index, call));
    }
    let groups: Vec<_> = by_file
        .into_par_iter()
        .map(|(file_index, calls)| read_file_rows(harness, &files[file_index], calls, full))
        .collect();
    let mut rows = Vec::new();
    for group in groups {
        rows.extend(group?);
    }
    rows.sort_unstable_by_key(|(index, _)| *index);
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

pub fn inner_tools(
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
    let groups: Vec<_> = files
        .par_iter()
        .map(|file| scan_file(source.harness, file, range, &filters))
        .collect();
    let mut calls = Vec::new();
    for (file_index, group) in groups.into_iter().enumerate() {
        calls.extend(group?.into_iter().map(|call| (file_index, call)));
    }
    calls.sort_by(|(_, a), (_, b)| b.timestamp.cmp(&a.timestamp));
    let total = calls.len();
    let by_tool = count_by_tool(calls.iter().map(|(_, call)| call.tool.as_str()));
    calls.truncate(limit);
    let report = Report {
        calls: read_rows(source.harness, files, &calls, full)?,
        total,
        by_tool,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, 1, &report, |_| String::new())
}
