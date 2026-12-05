use std::borrow::Cow;
use std::collections::HashMap;

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::value::RawValue;

use super::super::json::{Text, object, string};
use super::super::{
    InnerArguments, InnerCall, InnerOutcome, InnerParent, InnerVisitor, ParentAttribution,
};
use super::{Event, Line, OutcomeItem, error_message};

/// The fields of an event that only a read of inner calls reads.
#[derive(Deserialize)]
struct CallEvent<'a> {
    #[serde(borrow)]
    turn_id: Option<&'a RawValue>,
    #[serde(borrow)]
    started_at_ms: Option<&'a RawValue>,
}

impl CallEvent<'_> {
    fn parent<'s>(&self, scripts: &'s Scripts) -> Option<InnerParent<'s>> {
        let turn = self.turn_id.and_then(string)?;
        let started = Timestamp::from_millisecond(self.started_at_ms?.get().parse().ok()?).ok()?;
        scripts.only_running_at(&turn, started)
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

/// Where each `exec` call of a session is and when it ran, by turn.
#[derive(Default)]
pub(super) struct Scripts {
    current_turn: Option<String>,
    turns: HashMap<String, Vec<Script>>,
}

struct Script {
    call_id: String,
    entry_id: String,
    started: Timestamp,
    /// The first output of the call, or else the end of its turn.
    ended: Option<Timestamp>,
}

impl Scripts {
    pub(super) fn called(&mut self, call_id: &str, entry: u64, timestamp: &str) {
        if let (Some(turn), Ok(started)) = (&self.current_turn, timestamp.parse()) {
            self.turns.entry(turn.clone()).or_default().push(Script {
                call_id: call_id.to_owned(),
                entry_id: entry.to_string(),
                started,
                ended: None,
            });
        }
    }

    pub(super) fn returned(&mut self, call_id: &str, timestamp: &str) {
        let script = self
            .current_turn
            .as_ref()
            .and_then(|turn| self.turns.get_mut(turn))
            .into_iter()
            .flatten()
            .find(|script| script.call_id == call_id && script.ended.is_none());
        if let Some(script) = script {
            script.ended = timestamp.parse().ok();
        }
    }

    fn turn_ended(&mut self, turn: &str, timestamp: &str) {
        for script in self.turns.get_mut(turn).into_iter().flatten() {
            script.ended = script.ended.or_else(|| timestamp.parse().ok());
        }
    }

    /// The `exec` call of the turn that ran at this time, when only one did.
    fn only_running_at(&self, turn: &str, time: Timestamp) -> Option<InnerParent<'_>> {
        let mut running = self.turns.get(turn)?.iter().filter(|script| {
            script.started <= time && script.ended.is_none_or(|ended| time <= ended)
        });
        let (script, None) = (running.next()?, running.next()) else {
            return None;
        };
        Some(InnerParent {
            call_id: &script.call_id,
            entry_id: &script.entry_id,
            attribution: ParentAttribution::Inferred,
        })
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

pub(super) fn event(
    line: &Line<'_>,
    line_number: u64,
    scripts: &mut Scripts,
    visit: &mut InnerVisitor<'_>,
) {
    let Some(payload) = line.payload else {
        return;
    };
    let (Some(event), Some(times)) = (
        object::<Event<'_>>(payload),
        object::<CallEvent<'_>>(payload),
    ) else {
        return;
    };
    match event.kind.as_ref().map(|Text(kind)| kind.as_ref()) {
        Some("task_started") => {
            scripts.current_turn = times.turn_id.and_then(string).map(Cow::into_owned);
            return;
        }
        Some("task_complete" | "turn_aborted") => {
            if let (Some(turn), Some(Text(timestamp))) =
                (times.turn_id.and_then(string), &line.timestamp)
            {
                scripts.turn_ended(&turn, timestamp);
            }
            return;
        }
        Some("item_completed") => {}
        _ => return,
    }
    let (Some(Text(timestamp)), Some(raw)) = (&line.timestamp, event.item) else {
        return;
    };
    let (Some(mut item), Some(fields)) =
        (object::<OutcomeItem<'_>>(raw), object::<CallItem<'_>>(raw))
    else {
        return;
    };
    let outcome = if item.failed() {
        InnerOutcome::Error
    } else if item
        .status
        .as_ref()
        .is_some_and(|Text(status)| status == "completed")
    {
        InnerOutcome::Ok
    } else {
        InnerOutcome::Unknown
    };
    // A script's calls get ids of their own; any other id is a call of the model.
    let Some(Text(call_id)) = item.id.take().filter(|Text(id)| id.starts_with("exec-")) else {
        return;
    };
    let record_id = line.ordinal.unwrap_or(line_number).to_string();
    let Some(recorded) = recorded(item, fields) else {
        return;
    };
    visit(InnerCall {
        record_id: &record_id,
        call_id: &call_id,
        timestamp,
        tool: &recorded.tool,
        parent: times.parent(scripts),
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
