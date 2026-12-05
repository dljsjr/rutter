use std::borrow::Cow;
use std::path::PathBuf;

use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::block::Kind;

use super::json::{Text, object, string, tool_call_text, unicode_escapes_are_paired, varchar};
use super::{
    Block, Boundary, Entry, EntryKind, Environment, InnerArguments, InnerCall, InnerOutcome,
    InnerParent, InnerVisitor, ParentAttribution, Role, Row, SessionRow, Tool,
};

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type", borrow)]
    kind: Text<'a>,
    #[serde(borrow)]
    id: Option<Text<'a>>,
    #[serde(rename = "parentId", borrow)]
    parent_id: Option<Text<'a>>,
    #[serde(borrow)]
    timestamp: Option<Text<'a>>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
    #[serde(borrow)]
    cwd: Option<Text<'a>>,
    #[serde(borrow)]
    name: Option<Text<'a>>,
    #[serde(rename = "firstKeptEntryId", borrow)]
    first_kept: Option<Text<'a>>,
}

#[derive(Default, Deserialize)]
struct Message<'a> {
    #[serde(borrow)]
    role: Option<Text<'a>>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
    #[serde(rename = "toolCallId", borrow)]
    tool_call_id: Option<&'a RawValue>,
    #[serde(rename = "isError", borrow)]
    is_error: Option<&'a RawValue>,
    #[serde(rename = "stopReason", borrow)]
    stop_reason: Option<&'a RawValue>,
    #[serde(rename = "errorMessage", borrow)]
    error_message: Option<&'a RawValue>,
    #[serde(rename = "nestedCalls", borrow)]
    nested_calls: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct NestedCalls<'a> {
    #[serde(borrow)]
    calls: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
struct NestedCall<'a> {
    #[serde(borrow)]
    status: Option<&'a RawValue>,
    #[serde(borrow)]
    error: Option<&'a RawValue>,
    #[serde(borrow)]
    id: Option<&'a RawValue>,
    #[serde(borrow)]
    name: Option<&'a RawValue>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
    #[serde(rename = "argumentsBytes", borrow)]
    arguments_bytes: Option<&'a RawValue>,
}

impl NestedCall<'_> {
    fn outcome(&self) -> Option<InnerOutcome> {
        match self.status.and_then(string).as_deref()? {
            "ok" => Some(InnerOutcome::Ok),
            "error" => Some(InnerOutcome::Error),
            "unfinished" => Some(InnerOutcome::Unfinished),
            _ => None,
        }
    }

    fn arguments(&self) -> Option<InnerArguments<'_>> {
        if let Some(arguments) = self.arguments {
            return Some(InnerArguments::Recorded(arguments.get()));
        }
        let bytes = self.arguments_bytes?.get().parse().ok()?;
        Some(InnerArguments::Omitted { bytes })
    }

    fn emit(
        &self,
        timestamp: &str,
        parent: InnerParent<'_>,
        outcome: InnerOutcome,
        failure: Option<&str>,
        visit: &mut InnerVisitor<'_>,
    ) {
        let (Some(call_id), Some(tool), Some(arguments)) = (
            self.id.and_then(string),
            self.name.and_then(string),
            self.arguments(),
        ) else {
            return;
        };
        visit(InnerCall {
            record_id: parent.entry_id,
            call_id: &call_id,
            timestamp,
            tool: &tool,
            parent: Some(parent),
            outcome,
            arguments,
            result: None,
            failure,
        });
    }
}

struct ToolResult<'a> {
    call_id: Option<Cow<'a, str>>,
    error: bool,
    failures: Vec<Cow<'a, str>>,
}

impl<'a> Message<'a> {
    fn tool_result(
        &self,
        id: &str,
        timestamp: &str,
        mut inner: Option<&mut InnerVisitor<'_>>,
    ) -> ToolResult<'a> {
        let mut result = ToolResult {
            call_id: self.tool_call_id.and_then(string),
            error: self.is_error.is_some_and(|flag| flag.get() == "true"),
            failures: Vec::new(),
        };
        let calls = self
            .nested_calls
            .and_then(object::<NestedCalls<'a>>)
            .map(|nested| nested.calls)
            .unwrap_or_default();
        for call in calls.into_iter().filter_map(object::<NestedCall<'a>>) {
            let outcome = call.outcome();
            let failure = if outcome == Some(InnerOutcome::Error) {
                result.error = true;
                call.error.and_then(string)
            } else {
                None
            };
            if let (Some(visit), Some(parent), Some(outcome)) =
                (inner.as_deref_mut(), result.call_id.as_deref(), outcome)
            {
                call.emit(
                    timestamp,
                    InnerParent {
                        call_id: parent,
                        entry_id: id,
                        attribution: ParentAttribution::Recorded,
                    },
                    outcome,
                    failure.as_deref(),
                    visit,
                );
            }
            result.failures.extend(failure);
        }
        result
    }

    fn failure(&self) -> Option<Cow<'a, str>> {
        if self.stop_reason.and_then(string).as_deref() != Some("error") {
            return None;
        }
        self.error_message.and_then(string)
    }
}

/// A failed reply whose error block waits for the next user or assistant
/// message that continues it: pi records each failed attempt and retries it
/// as the attempt's child, so only an attempt that no reply follows stopped
/// the agent.
struct Failure {
    continued_by: String,
    entry_id: String,
    timestamp: String,
    ordinal: u32,
    message: String,
}

impl Failure {
    fn emit(&self, visit: &mut impl FnMut(Row<'_>)) {
        visit(Row::Block(Block {
            entry_id: &self.entry_id,
            timestamp: &self.timestamp,
            ordinal: self.ordinal,
            kind: Kind::Error,
            text: &self.message,
            tool: None,
        }));
    }
}

#[derive(Deserialize)]
struct ContentBlock<'a> {
    #[serde(rename = "type", borrow)]
    kind: Text<'a>,
    #[serde(borrow)]
    text: Option<&'a RawValue>,
    #[serde(borrow)]
    thinking: Option<&'a RawValue>,
    #[serde(borrow)]
    id: Option<&'a RawValue>,
    #[serde(borrow)]
    name: Option<&'a RawValue>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
}

impl<'a> ContentBlock<'a> {
    fn emit(self, kind: Kind, emit: &mut impl FnMut(Kind, &str, Option<Tool<'_>>)) {
        let (kind, text) = match (kind, self.kind.0.as_ref()) {
            (_, "text") => (kind, self.text.and_then(varchar)),
            (Kind::Assistant, "thinking") => (Kind::Thinking, self.thinking.and_then(varchar)),
            (Kind::Assistant, "toolCall") => {
                if let Some(name) = self.name.and_then(varchar)
                    && let Some(text) = tool_call_text(&name, self.arguments)
                {
                    let id = self.id.and_then(string);
                    let tool = id.as_deref().map(|id| Tool::Call { id, name: &name });
                    emit(Kind::ToolCall, &text, tool);
                }
                return;
            }
            _ => return,
        };
        if let Some(text) = text {
            emit(kind, &text, None);
        }
    }
}

fn content_blocks(
    content: &RawValue,
    kind: Kind,
    mut emit: impl FnMut(Kind, &str, Option<Tool<'_>>),
) {
    struct Blocks<F>(Kind, F);

    impl<'de, F: FnMut(Kind, &str, Option<Tool<'_>>)> Visitor<'de> for Blocks<F> {
        type Value = ();

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an array of pi content blocks")
        }

        fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
            while let Some(raw) = seq.next_element::<&RawValue>()? {
                if let Some(block) = object::<ContentBlock<'_>>(raw) {
                    block.emit(self.0, &mut self.1);
                }
            }
            Ok(())
        }
    }

    let json = content.get();
    if json.starts_with('[') {
        // RawValue has already checked the array syntax.
        let _ = serde_json::Deserializer::from_str(json).deserialize_seq(Blocks(kind, emit));
    } else if let Some(text) = string(content) {
        emit(kind, &text, None);
    }
}

#[derive(Default)]
pub(super) struct Reader {
    header: Option<SessionRow>,
    latest_name: Option<(String, String)>,
    has_entry: bool,
    failures: Vec<Failure>,
}

impl Reader {
    pub(super) fn line(
        &mut self,
        line: &str,
        visit: &mut impl FnMut(Row<'_>),
        inner: Option<&mut InnerVisitor<'_>>,
    ) {
        if !line.trim_start().starts_with('{') || !unicode_escapes_are_paired(line) {
            return;
        }
        let Ok(line) = serde_json::from_str::<Line<'_>>(line) else {
            return;
        };
        if line.kind.0 == "session" {
            if self.header.is_none()
                && let (Some(Text(started)), Some(Text(cwd))) = (line.timestamp, line.cwd)
            {
                self.header = Some(SessionRow {
                    started: started.into_owned(),
                    cwd: cwd.into_owned(),
                    name: None,
                });
            }
            return;
        }
        let (Some(Text(id)), Some(Text(timestamp))) = (line.id, line.timestamp) else {
            return;
        };
        let message = (line.kind.0 == "message").then(|| {
            line.message
                .and_then(object::<Message<'_>>)
                .unwrap_or_default()
        });
        let (kind, blocks, result) = match &message {
            Some(message) => match message.role.as_ref().map(|text| text.0.as_ref()) {
                Some("user") => (
                    EntryKind::Message(Role::User),
                    Some((Kind::User, message.content)),
                    None,
                ),
                Some("assistant") => (
                    EntryKind::Message(Role::Assistant),
                    Some((Kind::Assistant, message.content)),
                    None,
                ),
                Some("toolResult") => (
                    EntryKind::Other,
                    Some((Kind::ToolResult, message.content)),
                    Some(message.tool_result(&id, &timestamp, inner)),
                ),
                _ => (EntryKind::Other, None, None),
            },
            None => match line.kind.0.as_ref() {
                "custom_message" => (
                    EntryKind::Other,
                    Some((Kind::CustomMessage, line.content)),
                    None,
                ),
                "compaction" => {
                    // Pi records a compaction that keeps nothing as keeping itself.
                    let first_kept = line
                        .first_kept
                        .as_ref()
                        .map(|Text(kept)| kept.as_ref())
                        .filter(|kept| *kept != id.as_ref());
                    (
                        EntryKind::Boundary(Boundary::Compaction { first_kept }),
                        None,
                        None,
                    )
                }
                "branch_summary" => (EntryKind::Boundary(Boundary::BranchSummary), None, None),
                _ => (EntryKind::Other, None, None),
            },
        };
        if line.kind.0 == "session_info"
            && let Some(Text(name)) = line.name
            && self
                .latest_name
                .as_ref()
                .is_none_or(|(latest, _)| timestamp.as_ref() > latest.as_str())
        {
            self.latest_name = Some((timestamp.to_string(), name.into_owned()));
        }
        self.has_entry = true;
        let parent_id = line.parent_id.as_ref().map(|text| text.0.as_ref());
        self.continue_failures(&id, parent_id, kind, visit);
        visit(Row::Entry(Entry {
            id: &id,
            parent_id,
            timestamp: &timestamp,
            kind,
        }));
        let mut ordinal = 0u32;
        if let Some((kind, content)) = blocks {
            let mark = result.as_ref().and_then(|result| {
                Some(Tool::Result {
                    call_id: result.call_id.as_deref()?,
                    error: result.error,
                })
            });
            let mut emit = |kind: Kind, text: &str, tool: Option<Tool<'_>>| {
                if !text.is_empty()
                    && let Some(next) = ordinal.checked_add(1)
                {
                    ordinal = next;
                    visit(Row::Block(Block {
                        entry_id: &id,
                        timestamp: &timestamp,
                        ordinal,
                        kind,
                        text,
                        tool: tool.or(mark),
                    }));
                }
            };
            if let Some(content) = content {
                content_blocks(content, kind, &mut emit);
            }
            for failure in result.iter().flat_map(|result| &result.failures) {
                emit(Kind::ToolResult, failure, None);
            }
        }
        if let Some(message) = message.as_ref().and_then(Message::failure)
            && let Some(ordinal) = ordinal.checked_add(1)
        {
            self.failures.push(Failure {
                continued_by: id.to_string(),
                entry_id: id.to_string(),
                timestamp: timestamp.to_string(),
                ordinal,
                message: message.into_owned(),
            });
        }
    }

    fn continue_failures(
        &mut self,
        id: &str,
        parent_id: Option<&str>,
        kind: EntryKind<'_>,
        visit: &mut impl FnMut(Row<'_>),
    ) {
        let Some(index) = parent_id.and_then(|parent| {
            self.failures
                .iter()
                .position(|failure| failure.continued_by == parent)
        }) else {
            return;
        };
        match kind {
            EntryKind::Message(Role::User) => self.failures.remove(index).emit(visit),
            EntryKind::Message(Role::Assistant) => {
                self.failures.remove(index);
            }
            EntryKind::Boundary(_) | EntryKind::Other => {
                self.failures[index].continued_by = id.to_owned();
            }
        }
    }

    pub(super) fn finish(self, visit: &mut impl FnMut(Row<'_>)) -> Option<SessionRow> {
        for failure in &self.failures {
            failure.emit(visit);
        }
        let mut session = self.header.filter(|_| self.has_entry)?;
        session.name = self
            .latest_name
            .map(|(_, name)| name)
            .filter(|name| !name.is_empty());
        Some(session)
    }
}

pub(super) fn caller_file(env: &Environment<'_>) -> Option<PathBuf> {
    env("PI_SESSION_FILE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
