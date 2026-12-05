use std::borrow::Cow;
use std::collections::HashMap;

use super::{Excerpt, Filters, arguments, count_by_tool, read_again, scan_files, select};
use crate::error::Error;
use crate::format::{self, Format};
use crate::harness::{Harness, InnerArguments, InnerCall, InnerOutcome};
use crate::output;
use crate::scope::{Scope, SessionFile, Source};
use crate::time::TimeRange;
use crate::tools_output::inner::{self, CallRow, ParentRow, Report};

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

pub fn matches(call: &InnerCall<'_>, range: &TimeRange, filters: &Filters<'_>) -> bool {
    range.contains(call.timestamp)
        && (!filters.errors || call.outcome == InnerOutcome::Error)
        && filters.tool.is_none_or(|tool| tool.matches(call.tool))
        && filters
            .call
            .is_none_or(|regex| regex.is_match(&call_text(call.tool, call.arguments)))
        && filters.result.is_none_or(|regex| {
            [call.result, call.failure]
                .into_iter()
                .flatten()
                .any(|text| regex.is_match(text))
        })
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

pub fn call_row(
    session_id: &str,
    call: &InnerCall<'_>,
    filters: &Filters<'_>,
    full: bool,
) -> CallRow {
    let (arguments, arguments_bytes) = match call.arguments {
        InnerArguments::Recorded(_) => {
            let text = call_text(call.tool, call.arguments);
            (Some(arguments(&text, call.tool, filters.call, full)), None)
        }
        InnerArguments::Omitted { bytes } => (None, Some(bytes)),
        InnerArguments::Missing => (None, None),
    };
    let excerpt = Excerpt::new(filters.result, full);
    let output = |text| excerpt.of(text);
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
        result: call.result.map(output),
        failure: call.failure.map(output),
    }
}

fn read_file_rows(
    harness: Harness,
    file: &SessionFile,
    calls: Vec<(usize, &Coordinate)>,
    filters: &Filters<'_>,
    full: bool,
) -> Result<Vec<(usize, CallRow)>, Error> {
    let wanted: HashMap<_, _> = calls
        .iter()
        .map(|(index, call)| ((call.record_id.as_str(), call.call_id.as_str()), *index))
        .collect();
    let mut rows = Vec::new();
    harness.read_inner(&file.path, |call| {
        if let Some(index) = wanted.get(&(call.record_id, call.call_id)) {
            rows.push((*index, call_row(&file.session_id, &call, filters, full)));
        }
    })?;
    Ok(rows)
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
    let mut calls = scan_files(files, |file| {
        scan_file(source.harness, file, range, &filters)
    })?;
    // The sort is stable, so calls that tie keep the order in which the reader gave them.
    calls.sort_by(|(a_file, a), (b_file, b)| {
        b.timestamp
            .cmp(&a.timestamp)
            .then_with(|| files[*a_file].session_id.cmp(&files[*b_file].session_id))
    });
    let total = calls.len();
    let by_tool = count_by_tool(calls.iter().map(|(_, call)| call.tool.as_str()));
    calls.truncate(limit);
    let report = Report {
        calls: read_again(files, &calls, |file, calls| {
            read_file_rows(source.harness, file, calls, &filters, full)
        })?,
        total,
        by_tool,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, 1, &report, |report| {
        inner::render(report, filters.errors, full)
    })
}
