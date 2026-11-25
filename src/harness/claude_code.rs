use std::collections::HashMap;
use std::rc::Rc;

use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::block::Kind;

use super::json::{Text, object, string, tool_call_text, unicode_escapes_are_paired, varchar};
use super::{Block, Boundary, Entry, EntryKind, Role, Row, SessionRow, Tool};

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(rename = "uuid", borrow)]
    id: Option<Text<'a>>,
    #[serde(borrow)]
    timestamp: Option<Text<'a>>,
    #[serde(rename = "parentUuid", borrow)]
    parent_id: Option<Text<'a>>,
    #[serde(rename = "logicalParentUuid", borrow)]
    logical_parent_id: Option<Text<'a>>,
    #[serde(rename = "isMeta", borrow)]
    meta: Option<&'a RawValue>,
    #[serde(rename = "isCompactSummary", borrow)]
    compact: Option<&'a RawValue>,
    #[serde(rename = "isApiErrorMessage", borrow)]
    api_error: Option<&'a RawValue>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
    #[serde(borrow)]
    attachment: Option<&'a RawValue>,
    #[serde(borrow)]
    cwd: Option<Text<'a>>,
    #[serde(rename = "customTitle", borrow)]
    custom_title: Option<Text<'a>>,
    #[serde(rename = "aiTitle", borrow)]
    ai_title: Option<Text<'a>>,
    #[serde(borrow)]
    subtype: Option<Text<'a>>,
    #[serde(rename = "compactMetadata", borrow)]
    compact_metadata: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct CompactMetadata<'a> {
    #[serde(rename = "preservedSegment", borrow)]
    preserved: Option<PreservedSegment<'a>>,
}

#[derive(Deserialize)]
struct PreservedSegment<'a> {
    #[serde(rename = "headUuid", borrow)]
    head: Option<Text<'a>>,
}

#[derive(Deserialize)]
struct Attachment<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(rename = "commandMode", borrow)]
    mode: Option<Text<'a>>,
    #[serde(rename = "isMeta", borrow)]
    meta: Option<&'a RawValue>,
    #[serde(borrow)]
    prompt: Option<&'a RawValue>,
}

impl<'a> Attachment<'a> {
    fn queued(self) -> Option<(Kind, &'a RawValue)> {
        let prompt = self.prompt?;
        if self.kind?.0 != "queued_command" || !prompt.get().starts_with('"') {
            return None;
        }
        let user = !is_true(self.meta) && self.mode.is_some_and(|text| text.0 == "prompt");
        Some((
            if user {
                Kind::User
            } else {
                Kind::CustomMessage
            },
            prompt,
        ))
    }
}

#[derive(Default, Deserialize)]
struct Message<'a> {
    #[serde(borrow)]
    id: Option<Text<'a>>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Part<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(borrow)]
    text: Option<&'a RawValue>,
    #[serde(borrow)]
    thinking: Option<&'a RawValue>,
    #[serde(borrow)]
    name: Option<&'a RawValue>,
    #[serde(borrow)]
    input: Option<&'a RawValue>,
    #[serde(borrow)]
    id: Option<&'a RawValue>,
    #[serde(borrow)]
    tool_use_id: Option<&'a RawValue>,
    #[serde(borrow)]
    is_error: Option<&'a RawValue>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

impl<'a> Part<'a> {
    fn kind(&self) -> &str {
        self.kind.as_ref().map_or("", |text| text.0.as_ref())
    }

    fn blocks(self, kind: Kind, emit: &mut impl FnMut(Kind, &str, Option<Tool<'_>>)) {
        let (kind, text) = match (kind, self.kind()) {
            (_, "text") => (kind, self.text.and_then(varchar)),
            (Kind::Assistant, "thinking") => (Kind::Thinking, self.thinking.and_then(varchar)),
            (Kind::Assistant, "tool_use") => {
                if let Some(name) = self.name.and_then(varchar)
                    && let Some(text) = tool_call_text(&name, self.input)
                {
                    let id = self.id.and_then(string);
                    let tool = id.as_deref().map(|id| Tool::Call { id, name: &name });
                    emit(Kind::ToolCall, &text, tool);
                }
                return;
            }
            (Kind::User | Kind::CustomMessage, "tool_result") => {
                if let Some(content) = self.content {
                    let id = self.tool_use_id.and_then(string);
                    let tool = id.as_deref().map(|call_id| Tool::Result {
                        call_id,
                        error: is_true(self.is_error),
                    });
                    Self::tool_results(content, |text| emit(Kind::ToolResult, text, tool));
                }
                return;
            }
            _ => return,
        };
        if let Some(text) = text {
            emit(kind, &text, None);
        }
    }

    fn tool_results(content: &'a RawValue, mut emit: impl FnMut(&str)) {
        if let Some(text) = string(content) {
            emit(&text);
        } else {
            parts(content, |_, part| {
                if part.kind() == "text"
                    && let Some(text) = part.text.and_then(varchar)
                {
                    emit(&text);
                }
            });
        }
    }
}

fn parts<'a>(content: &'a RawValue, visit: impl FnMut(usize, Part<'a>)) {
    struct Parts<F>(F);

    impl<'de, F: FnMut(usize, Part<'de>)> Visitor<'de> for Parts<F> {
        type Value = ();

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an array of Claude Code content blocks")
        }

        fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
            let mut index = 0;
            while let Some(raw) = seq.next_element::<&RawValue>()? {
                if let Some(part) = object::<Part<'_>>(raw) {
                    (self.0)(index, part);
                }
                index += 1;
            }
            Ok(())
        }
    }

    if content.get().starts_with('[') {
        let _ = serde_json::Deserializer::from_str(content.get()).deserialize_seq(Parts(visit));
    }
}

fn is_true(raw: Option<&RawValue>) -> bool {
    let Some(raw) = raw else {
        return false;
    };
    match raw.get() {
        "true" => true,
        json if json.starts_with('"') => varchar(raw).is_some_and(|text| {
            ["true", "t", "yes", "y", "1"]
                .iter()
                .any(|yes| text.eq_ignore_ascii_case(yes))
        }),
        json if json.starts_with(['-', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9']) => {
            json.parse::<f64>().is_ok_and(|number| number != 0.0)
        }
        _ => false,
    }
}

#[derive(Default)]
enum Unit<'a> {
    #[default]
    Single,
    Reply(Text<'a>),
    Results {
        reply: usize,
    },
}

#[derive(Default)]
enum HeadKind {
    Message(Role),
    Compaction {
        first_kept_line: Option<String>,
    },
    #[default]
    Other,
}

impl HeadKind {
    fn message(role: Option<Role>) -> Self {
        role.map_or(Self::Other, Self::Message)
    }
}

#[derive(Default)]
struct Conversation<'a> {
    unit: Unit<'a>,
    kind: HeadKind,
    content: Option<(Kind, &'a RawValue)>,
    compact: bool,
}

enum Parent {
    Line(String),
    Reply(usize),
}

struct Head {
    id: Rc<str>,
    timestamp: String,
    parent: Option<Parent>,
    kind: HeadKind,
    ordinal: u32,
}

#[derive(Default)]
struct Metadata {
    started: Option<String>,
    earliest_cwd: Option<(String, String)>,
    custom_title: Option<String>,
    ai_title: Option<String>,
}

impl Metadata {
    fn titles(&mut self, custom: Option<Text<'_>>, ai: Option<Text<'_>>) {
        for (latest, title) in [(&mut self.custom_title, custom), (&mut self.ai_title, ai)] {
            if let Some(Text(title)) = title
                && !title.is_empty()
            {
                *latest = Some(title.into_owned());
            }
        }
    }

    fn entry(&mut self, timestamp: &str, cwd: Option<Text<'_>>) {
        if self
            .started
            .as_deref()
            .is_none_or(|started| timestamp < started)
        {
            self.started = Some(timestamp.into());
        }
        // The earliest non-null cwd, chosen apart from the earliest timestamp.
        if let Some(Text(cwd)) = cwd
            && self
                .earliest_cwd
                .as_ref()
                .is_none_or(|(time, _)| timestamp < time.as_str())
        {
            self.earliest_cwd = Some((timestamp.into(), cwd.into_owned()));
        }
    }
}

#[derive(Default)]
pub(super) struct Reader {
    heads: Vec<Head>,
    line_heads: HashMap<Rc<str>, usize>,
    replies: HashMap<String, usize>,
    calls: HashMap<String, usize>,
    results: HashMap<usize, usize>,
    metadata: Metadata,
}

impl Reader {
    pub(super) fn line(&mut self, line: &str, visit: &mut impl FnMut(Row<'_>)) {
        if !line.trim_start().starts_with('{') || !unicode_escapes_are_paired(line) {
            return;
        }
        let Ok(mut line) = serde_json::from_str::<Line<'_>>(line) else {
            return;
        };
        self.metadata
            .titles(line.custom_title.take(), line.ai_title.take());
        let (Some(Text(id)), Some(Text(timestamp))) = (line.id.take(), line.timestamp.take())
        else {
            return;
        };
        self.metadata.entry(&timestamp, line.cwd.take());
        let Conversation {
            unit,
            kind,
            content,
            compact,
        } = self.conversation(&line);
        let id: Rc<str> = Rc::from(id.as_ref());
        let is_reply = matches!(unit, Unit::Reply(_));
        let existing = match &unit {
            Unit::Single => None,
            Unit::Reply(Text(mid)) => self.replies.get(mid.as_ref()).copied(),
            Unit::Results { reply } => self.results.get(reply).copied(),
        };
        let index = if let Some(index) = existing {
            index
        } else {
            let parent = match unit {
                Unit::Results { reply } => Some(Parent::Reply(reply)),
                _ => line
                    .parent_id
                    .or(line.logical_parent_id)
                    .map(|Text(parent)| Parent::Line(parent.into_owned())),
            };
            let index = self.heads.len();
            self.heads.push(Head {
                id: Rc::clone(&id),
                timestamp: timestamp.into_owned(),
                parent,
                kind,
                ordinal: 0,
            });
            match unit {
                Unit::Reply(Text(mid)) => {
                    self.replies.insert(mid.into_owned(), index);
                }
                Unit::Results { reply } => {
                    self.results.insert(reply, index);
                }
                Unit::Single => {}
            }
            index
        };
        self.line_heads.insert(id, index);
        if let Some((kind, content)) = content {
            let head = &mut self.heads[index];
            let mut emit = |kind, text: &str, tool: Option<Tool<'_>>| {
                if !text.is_empty()
                    && let Some(ordinal) = head.ordinal.checked_add(1)
                {
                    head.ordinal = ordinal;
                    visit(Row::Block(Block {
                        entry_id: &head.id,
                        timestamp: &head.timestamp,
                        ordinal,
                        kind,
                        text,
                        tool,
                    }));
                }
            };
            if content.get().starts_with('"') {
                if !compact && let Some(text) = string(content) {
                    emit(kind, &text, None);
                }
            } else {
                parts(content, |_, part| {
                    // A result can answer a call even when the call has no visible block.
                    if is_reply
                        && part.kind() == "tool_use"
                        && let Some(call) = part.id.and_then(varchar)
                    {
                        self.calls.insert(call.into_owned(), index);
                    }
                    if !compact {
                        part.blocks(kind, &mut emit);
                    }
                });
            }
        }
    }

    fn conversation<'a>(&self, line: &Line<'a>) -> Conversation<'a> {
        match line.kind.as_ref().map(|text| text.0.as_ref()) {
            Some("user") => {
                let message: Message<'_> = line.message.and_then(object).unwrap_or_default();
                let Some(content) = message.content else {
                    return Conversation::default();
                };
                let mut unit = Unit::Single;
                let mut has_result = false;
                parts(content, |index, part| {
                    if part.kind() == "tool_result" {
                        has_result = true;
                        if index == 0
                            && let Some(reply) = part
                                .tool_use_id
                                .and_then(varchar)
                                .and_then(|call| self.calls.get(call.as_ref()).copied())
                        {
                            unit = Unit::Results { reply };
                        }
                    }
                });
                let meta = is_true(line.meta);
                let compact = is_true(line.compact);
                Conversation {
                    unit,
                    kind: HeadKind::message(
                        (!meta && !compact && !has_result).then_some(Role::User),
                    ),
                    content: Some((
                        if meta {
                            Kind::CustomMessage
                        } else {
                            Kind::User
                        },
                        content,
                    )),
                    compact,
                }
            }
            Some("assistant") => {
                let message: Message<'_> = line.message.and_then(object).unwrap_or_default();
                Conversation {
                    unit: message.id.map_or(Unit::Single, Unit::Reply),
                    kind: HeadKind::Message(Role::Assistant),
                    content: message.content.map(|content| {
                        let kind = if is_true(line.api_error) {
                            Kind::Error
                        } else {
                            Kind::Assistant
                        };
                        (kind, content)
                    }),
                    compact: is_true(line.compact),
                }
            }
            Some("attachment") => {
                let content = line
                    .attachment
                    .and_then(object::<Attachment<'_>>)
                    .and_then(Attachment::queued);
                Conversation {
                    kind: HeadKind::message(
                        content
                            .is_some_and(|(kind, _)| kind == Kind::User)
                            .then_some(Role::User),
                    ),
                    content,
                    ..Conversation::default()
                }
            }
            Some("system")
                if line
                    .subtype
                    .as_ref()
                    .is_some_and(|text| text.0 == "compact_boundary") =>
            {
                let first_kept_line = line
                    .compact_metadata
                    .and_then(object::<CompactMetadata<'_>>)
                    .and_then(|metadata| metadata.preserved?.head)
                    .map(|Text(head)| head.into_owned());
                Conversation {
                    kind: HeadKind::Compaction { first_kept_line },
                    ..Conversation::default()
                }
            }
            _ => Conversation::default(),
        }
    }

    pub(super) fn finish(self, visit: &mut impl FnMut(Row<'_>)) -> Option<SessionRow> {
        // A parent UUID can name a line that was written after its child.
        for head in &self.heads {
            let parent = match &head.parent {
                Some(Parent::Line(id)) => self.line_heads.get(id.as_str()).copied(),
                Some(Parent::Reply(reply)) => Some(*reply),
                None => None,
            };
            let kind = match &head.kind {
                HeadKind::Message(role) => EntryKind::Message(*role),
                HeadKind::Compaction { first_kept_line } => {
                    EntryKind::Boundary(Boundary::Compaction {
                        first_kept: first_kept_line
                            .as_deref()
                            .and_then(|line| self.line_heads.get(line))
                            .map(|&index| self.heads[index].id.as_ref()),
                    })
                }
                HeadKind::Other => EntryKind::Other,
            };
            visit(Row::Entry(Entry {
                id: &head.id,
                parent_id: parent.map(|index| self.heads[index].id.as_ref()),
                timestamp: &head.timestamp,
                kind,
            }));
        }
        Some(SessionRow {
            started: self.metadata.started?,
            cwd: self.metadata.earliest_cwd?.1,
            name: self.metadata.custom_title.or(self.metadata.ai_title),
        })
    }
}
