use serde::Deserialize;
use serde_json::value::RawValue;

use super::super::json::{Text, object};
use super::super::{InnerArguments, InnerCall, InnerOutcome, InnerVisitor};
use super::{Event, Line, OutcomeItem};

/// The fields of a turn item that only an inner call reads.
#[derive(Deserialize)]
struct CallItem<'a> {
    #[serde(borrow)]
    command: Option<&'a RawValue>,
}

pub(super) fn emit(line: &Line<'_>, line_number: u64, visit: &mut InnerVisitor<'_>) {
    let Some(event) = line.payload.and_then(object::<Event<'_>>) else {
        return;
    };
    if event.kind.is_none_or(|Text(kind)| kind != "item_completed") {
        return;
    }
    let (Some(Text(timestamp)), Some(raw)) = (&line.timestamp, event.item) else {
        return;
    };
    let (Some(item), Some(fields)) = (object::<OutcomeItem<'_>>(raw), object::<CallItem<'_>>(raw))
    else {
        return;
    };
    let outcome = if item.failed() {
        InnerOutcome::Error
    } else {
        InnerOutcome::Ok
    };
    // A script's calls get ids of their own; any other id is a call of the model.
    let Some(Text(call_id)) = item.id.filter(|Text(id)| id.starts_with("exec-")) else {
        return;
    };
    let record_id = line.ordinal.unwrap_or(line_number).to_string();
    let result = item.aggregated_output.map(|Text(output)| output);
    visit(InnerCall {
        record_id: &record_id,
        call_id: &call_id,
        timestamp,
        tool: "exec_command",
        parent: None,
        outcome,
        arguments: fields.command.map_or(InnerArguments::Missing, |command| {
            InnerArguments::Recorded(command.get())
        }),
        result: result.as_deref(),
        failure: None,
    });
}
