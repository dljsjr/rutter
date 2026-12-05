use std::borrow::Cow;
use std::collections::HashMap;

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::value::RawValue;

use super::{Event, Line, OutcomeItem, error_message};
use crate::harness::json::{Text, object, string};
use crate::harness::{
    InnerArguments, InnerCall, InnerOutcome, InnerParent, InnerVisitor, ParentAttribution,
};

/// The fields of an event that place it in a turn and in time, which only a
/// read of inner calls reads.
#[derive(Deserialize)]
struct Placement<'a> {
    #[serde(borrow)]
    turn_id: Option<&'a RawValue>,
    #[serde(borrow)]
    started_at_ms: Option<&'a RawValue>,
}

impl<'a> Placement<'a> {
    fn turn(&self) -> Option<Cow<'a, str>> {
        self.turn_id.and_then(string)
    }

    fn started(&self) -> Option<Timestamp> {
        Timestamp::from_millisecond(self.started_at_ms?.get().parse().ok()?).ok()
    }
}

/// The fields of a turn item that only an inner call reads.
#[derive(Deserialize)]
struct CallItem<'a> {
    #[serde(borrow)]
    command: Option<&'a RawValue>,
    #[serde(borrow)]
    changes: Option<&'a RawValue>,
    #[serde(borrow)]
    server: Option<Text<'a>>,
    #[serde(borrow)]
    tool: Option<Text<'a>>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
    #[serde(rename = "kind", borrow)]
    extension: Option<Text<'a>>,
    #[serde(borrow)]
    action: Option<&'a RawValue>,
    #[serde(borrow)]
    results: Option<&'a RawValue>,
}

/// When each `exec` call of a session ran, by turn. Codex writes no parent on
/// an inner call, so its start time is the only link.
#[derive(Default)]
pub(super) struct Intervals {
    current_turn: Option<String>,
    turns: HashMap<String, Vec<Interval>>,
}

struct Interval {
    call_id: String,
    entry_id: String,
    started: Timestamp,
    /// The first output of the call, or else the end of its turn.
    ended: Option<Timestamp>,
}

impl Intervals {
    pub(super) fn called(&mut self, call_id: &str, entry: u64, timestamp: &str) {
        if let (Some(turn), Ok(started)) = (&self.current_turn, timestamp.parse()) {
            self.turns.entry(turn.clone()).or_default().push(Interval {
                call_id: call_id.to_owned(),
                entry_id: entry.to_string(),
                started,
                ended: None,
            });
        }
    }

    pub(super) fn returned(&mut self, call_id: &str, timestamp: &str) {
        let running = self
            .current_turn
            .as_ref()
            .and_then(|turn| self.turns.get_mut(turn))
            .into_iter()
            .flatten()
            .find(|interval| interval.call_id == call_id && interval.ended.is_none());
        if let Some(interval) = running {
            interval.ended = timestamp.parse().ok();
        }
    }

    fn turn_ended(&mut self, turn: &str, timestamp: &str) {
        for interval in self.turns.get_mut(turn).into_iter().flatten() {
            interval.ended = interval.ended.or_else(|| timestamp.parse().ok());
        }
    }

    /// The `exec` call of the turn that ran at this time, when only one did.
    fn parent(&self, turn: &str, time: Timestamp) -> Option<InnerParent<'_>> {
        let mut running = self.turns.get(turn)?.iter().filter(|interval| {
            interval.started <= time && interval.ended.is_none_or(|ended| time <= ended)
        });
        let (interval, None) = (running.next()?, running.next()) else {
            return None;
        };
        Some(InnerParent {
            call_id: &interval.call_id,
            entry_id: &interval.entry_id,
            attribution: ParentAttribution::Inferred,
        })
    }
}

pub(super) fn event(
    line: &Line<'_>,
    line_number: u64,
    intervals: &mut Intervals,
    visit: &mut InnerVisitor<'_>,
) {
    let Some(payload) = line.payload else {
        return;
    };
    let (Some(event), Some(placement)) = (
        object::<Event<'_>>(payload),
        object::<Placement<'_>>(payload),
    ) else {
        return;
    };
    match event.kind.as_ref().map(|Text(kind)| kind.as_ref()) {
        Some("task_started") => {
            intervals.current_turn = placement.turn().map(Cow::into_owned);
        }
        Some("task_complete" | "turn_aborted") => {
            if let (Some(turn), Some(Text(timestamp))) = (placement.turn(), &line.timestamp) {
                intervals.turn_ended(&turn, timestamp);
            }
        }
        Some("item_completed") => {
            let (Some(Text(timestamp)), Some(item)) = (&line.timestamp, event.item) else {
                return;
            };
            let parent = placement
                .turn()
                .zip(placement.started())
                .and_then(|(turn, started)| intervals.parent(&turn, started));
            let record_id = line.ordinal.unwrap_or(line_number).to_string();
            item_completed(item, &record_id, timestamp, parent, visit);
        }
        _ => {}
    }
}

fn item_completed(
    item: &RawValue,
    record_id: &str,
    timestamp: &str,
    parent: Option<InnerParent<'_>>,
    visit: &mut InnerVisitor<'_>,
) {
    let (Some(mut item), Some(fields)) = (
        object::<OutcomeItem<'_>>(item),
        object::<CallItem<'_>>(item),
    ) else {
        return;
    };
    // A script's calls get ids of their own; any other id is a call of the model.
    let Some(Text(call_id)) = item.id.take().filter(|Text(id)| id.starts_with("exec-")) else {
        return;
    };
    let outcome = outcome(&item);
    let Some(recorded) = recorded(item, fields) else {
        return;
    };
    visit(InnerCall {
        record_id,
        call_id: &call_id,
        timestamp,
        tool: &recorded.tool,
        parent,
        outcome,
        arguments: recorded
            .arguments
            .map_or(InnerArguments::Missing, |arguments| {
                InnerArguments::Recorded(arguments.get())
            }),
        result: recorded.result.as_deref(),
        failure: recorded.failure.as_deref(),
    });
}

fn outcome(item: &OutcomeItem<'_>) -> InnerOutcome {
    if item.failed() {
        InnerOutcome::Error
    } else if item
        .status
        .as_ref()
        .is_some_and(|Text(status)| status == "completed")
    {
        InnerOutcome::Ok
    } else {
        InnerOutcome::Unknown
    }
}

/// What an item of one type records about the call that it stands for.
struct Recorded<'a> {
    tool: Cow<'a, str>,
    arguments: Option<&'a RawValue>,
    result: Option<Cow<'a, str>>,
    failure: Option<Cow<'a, str>>,
}

fn recorded<'a>(item: OutcomeItem<'a>, fields: CallItem<'a>) -> Option<Recorded<'a>> {
    Some(match item.kind?.0.as_ref() {
        "CommandExecution" => Recorded {
            tool: Cow::Borrowed("exec_command"),
            arguments: fields.command,
            result: item.aggregated_output.map(|Text(output)| output),
            failure: None,
        },
        "FileChange" => Recorded {
            tool: Cow::Borrowed("apply_patch"),
            arguments: fields.changes,
            result: printed(item.stdout, item.stderr),
            failure: None,
        },
        "McpToolCall" => Recorded {
            tool: Cow::Owned(format!("{}.{}", fields.server?.0, fields.tool?.0)),
            arguments: fields.arguments,
            result: item.result.map(|result| Cow::Borrowed(result.get())),
            failure: error_message(item.error),
        },
        "Extension"
            if fields
                .extension
                .is_some_and(|Text(kind)| kind == "web.search") =>
        {
            Recorded {
                tool: Cow::Borrowed("web.search"),
                arguments: fields.action,
                result: fields.results.map(|results| Cow::Borrowed(results.get())),
                failure: None,
            }
        }
        _ => return None,
    })
}

/// What a patch printed, on either stream.
fn printed<'a>(stdout: Option<Text<'a>>, stderr: Option<Text<'a>>) -> Option<Cow<'a, str>> {
    match (stdout, stderr) {
        (Some(Text(mut printed)), Some(Text(stderr))) => {
            if !stderr.is_empty() {
                if !printed.is_empty() && !printed.ends_with('\n') {
                    printed.to_mut().push('\n');
                }
                printed.to_mut().push_str(&stderr);
            }
            Some(printed)
        }
        (stdout, stderr) => stdout.or(stderr).map(|Text(printed)| printed),
    }
}
