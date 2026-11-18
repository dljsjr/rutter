use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::block::Kind;

use super::json::{Text, append_json, object, unicode_escapes_are_paired, varchar};
use super::{Block, Entry, Role, Row, SessionRow};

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
    content: Option<&'a RawValue>,
}

impl<'a> Part<'a> {
    fn kind(&self) -> &str {
        self.kind.as_ref().map_or("", |text| text.0.as_ref())
    }

    fn blocks(self, kind: Kind, emit: &mut impl FnMut(Kind, &str)) {
        let (kind, text) = match (kind, self.kind()) {
            (_, "text") => (kind, self.text.and_then(varchar)),
            (Kind::Assistant, "thinking") => (Kind::Thinking, self.thinking.and_then(varchar)),
            (Kind::Assistant, "tool_use") => (Kind::ToolCall, self.tool_call()),
            (Kind::User | Kind::CustomMessage, "tool_result") => {
                if let Some(content) = self.content {
                    Self::tool_results(content, emit);
                }
                return;
            }
            _ => return,
        };
        if let Some(text) = text {
            emit(kind, &text);
        }
    }

    fn tool_results(content: &'a RawValue, emit: &mut impl FnMut(Kind, &str)) {
        if content.get().starts_with('"')
            && let Some(text) = varchar(content)
        {
            emit(Kind::ToolResult, &text);
        } else {
            parts(content, |_, part| {
                if part.kind() == "text"
                    && let Some(text) = part.text.and_then(varchar)
                {
                    emit(Kind::ToolResult, &text);
                }
            });
        }
    }

    fn tool_call(&self) -> Option<Cow<'a, str>> {
        let name = varchar(self.name?)?;
        let Some(input) = self.input else {
            return Some(name);
        };
        let mut text = name.into_owned();
        text.push(' ');
        append_json(&mut text, input)?;
        Some(text.into())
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
struct Conversation<'a> {
    unit: Unit<'a>,
    role: Option<Role>,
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
    role: Option<Role>,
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
        // The SQL's arg_min skips null cwd independently of min(timestamp).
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
            role,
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
                role,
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
            let mut emit = |kind, text: &str| {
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
                    }));
                }
            };
            if content.get().starts_with('"') {
                if !compact && let Some(text) = varchar(content) {
                    emit(kind, &text);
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
                    role: (!meta && !compact && !has_result).then_some(Role::User),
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
                    role: Some(Role::Assistant),
                    content: message.content.map(|content| (Kind::Assistant, content)),
                    compact: is_true(line.compact),
                }
            }
            Some("attachment") => {
                let content = line
                    .attachment
                    .and_then(object::<Attachment<'_>>)
                    .and_then(Attachment::queued);
                Conversation {
                    role: content
                        .is_some_and(|(kind, _)| kind == Kind::User)
                        .then_some(Role::User),
                    content,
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
            visit(Row::Entry(Entry {
                id: &head.id,
                parent_id: parent.map(|index| self.heads[index].id.as_ref()),
                timestamp: &head.timestamp,
                role: head.role,
            }));
        }
        Some(SessionRow {
            started: self.metadata.started?,
            cwd: self.metadata.earliest_cwd?.1,
            name: self.metadata.custom_title.or(self.metadata.ai_title),
        })
    }
}

pub fn tables(files: &str) -> String {
    SQL.replace("__FILES__", files)
}

// A file with invalid UTF-8 is split into lines on its escaped text (BLOB to VARCHAR
// writes every non-ASCII byte as \xNN and a backslash as \x5C, so `\x0A` is only a
// newline). A line that does not decode becomes NULL and is dropped by the WHERE below.
const SQL: &str = r#"
src_json AS (
    SELECT filename, n, TRY(from_json(line, '{"type":"VARCHAR","uuid":"VARCHAR","parentUuid":"VARCHAR","logicalParentUuid":"VARCHAR","timestamp":"VARCHAR","cwd":"VARCHAR","isMeta":"BOOLEAN","isCompactSummary":"BOOLEAN","customTitle":"VARCHAR","aiTitle":"VARCHAR","attachment":{"type":"VARCHAR","prompt":"JSON","commandMode":"VARCHAR","isMeta":"BOOLEAN"},"message":{"id":"VARCHAR","content":"JSON"}}')) AS j
    FROM (SELECT filename, unnest(lines) AS line, generate_subscripts(lines, 1) AS n
          FROM (SELECT filename,
                       CASE WHEN text IS NOT NULL THEN string_split(text, chr(10))
                            ELSE list_transform(string_split(content::VARCHAR, '\x0A'), lambda l: TRY(decode(l::BLOB))) END AS lines
                FROM (SELECT filename, content, TRY(decode(content)) AS text FROM read_blob(__FILES__))))
    WHERE contains(line, '"uuid"') OR contains(line, 'Title"')
), src_raw AS (
    SELECT filename, n, j.type AS type, j.uuid AS id, coalesce(j.parentUuid, j.logicalParentUuid) AS raw_parent, j.timestamp AS timestamp, j.cwd AS cwd,
           j.customTitle AS customTitle, j.aiTitle AS aiTitle, j.isMeta IS TRUE AS meta, j.isCompactSummary IS TRUE AS compact,
           j.attachment AS attachment, j.message.id AS mid, j.message.content AS content
    FROM src_json WHERE j IS NOT NULL
), src_parts AS (
    SELECT filename, n, id, type, meta, unnest(list) AS b, generate_subscripts(list, 1) AS outer_index
    FROM (
        SELECT filename, n, id, type, meta,
               CASE json_type(content)
                   WHEN 'VARCHAR' THEN [{'type': 'text', 'text': json_extract_string(content, '$'), 'thinking': NULL, 'name': NULL, 'input': NULL::JSON, 'content': NULL::JSON}]
                   WHEN 'ARRAY' THEN json_transform(content, '[{"type":"VARCHAR","text":"VARCHAR","thinking":"VARCHAR","name":"VARCHAR","input":"JSON","content":"JSON"}]')
                   ELSE [] END AS list
        FROM src_raw WHERE id IS NOT NULL AND type IN ('user', 'assistant') AND NOT compact
    )
), src_queued AS (
    SELECT filename, n, id,
           CASE WHEN attachment.commandMode = 'prompt' AND attachment.isMeta IS NOT TRUE THEN 'user' ELSE 'custom_message' END AS kind,
           json_extract_string(attachment.prompt, '$') AS text
    FROM src_raw
    WHERE id IS NOT NULL AND type = 'attachment' AND attachment.type = 'queued_command'
          AND json_type(attachment.prompt) = 'VARCHAR'
), src_calls AS (
    SELECT DISTINCT filename, b.value->>'id' AS call_id, mid
    FROM src_raw, json_each(content) b
    WHERE src_raw.id IS NOT NULL AND src_raw.type = 'assistant' AND mid IS NOT NULL
          AND json_type(content) = 'ARRAY' AND b.value->>'type' = 'tool_use'
), src_light AS (
    SELECT r.filename, r.n, r.id, raw_parent, timestamp, type, mid,
           CASE WHEN type = 'user' AND json_type(content) = 'ARRAY'
                     AND json_extract_string(content, '$[0].type') = 'tool_result'
                THEN json_extract_string(content, '$[0].tool_use_id') END AS answers,
           CASE WHEN type = 'assistant' THEN 'assistant'
                WHEN type = 'user' AND NOT meta AND NOT compact
                     AND (json_type(content) = 'VARCHAR' OR NOT list_contains(json_extract_string(content, '$[*].type'), 'tool_result')) THEN 'user'
                WHEN q.kind = 'user' THEN q.kind END AS role
    FROM src_raw r LEFT JOIN src_queued q ON q.filename = r.filename AND q.n = r.n
    WHERE r.id IS NOT NULL
), src_lines AS (
    SELECT l.filename, l.n, l.id, l.raw_parent, l.timestamp, l.role,
           CASE WHEN l.type = 'assistant' AND l.mid IS NOT NULL THEN 'a:' || l.mid
                WHEN c.mid IS NOT NULL THEN 'r:' || c.mid ELSE 'e:' || l.id END AS unit
    FROM src_light l LEFT JOIN src_calls c ON c.filename = l.filename AND c.call_id = l.answers
), src_heads AS (
    SELECT filename, unit, arg_min(id, n) AS id, arg_min(timestamp, n) AS timestamp,
           any_value(role) AS role, min(n) AS first_line
    FROM src_lines GROUP BY filename, unit
), entries AS (
    SELECT h.filename, h.id, CASE WHEN h.unit LIKE 'r:%' THEN reply.id ELSE parent.id END AS parent_id, h.timestamp, h.role
    FROM src_heads h
    JOIN src_lines first ON first.filename = h.filename AND first.n = h.first_line
    LEFT JOIN src_heads reply ON h.unit LIKE 'r:%' AND reply.filename = h.filename AND reply.unit = 'a:' || substr(h.unit, 3)
    LEFT JOIN src_lines pl ON h.unit NOT LIKE 'r:%' AND pl.filename = h.filename AND pl.id = first.raw_parent
    LEFT JOIN src_heads parent ON parent.filename = pl.filename AND parent.unit = pl.unit
), blocks AS (
    SELECT x.filename, h.id, h.timestamp,
           row_number() OVER (PARTITION BY x.filename, h.id ORDER BY x.n, x.outer_index, x.inner_index) AS ordinal,
           x.kind, x.text FROM (
    SELECT filename, n, id AS line_id, outer_index, 0 AS inner_index,
           CASE WHEN type = 'assistant' AND b.type = 'text' THEN 'assistant'
                WHEN type = 'assistant' AND b.type = 'thinking' THEN 'thinking'
                WHEN type = 'assistant' AND b.type = 'tool_use' THEN 'tool_call'
                WHEN type = 'user' AND b.type = 'text' AND meta THEN 'custom_message'
                WHEN type = 'user' AND b.type = 'text' THEN 'user'
                WHEN type = 'user' AND b.type = 'tool_result' AND json_type(b.content) = 'VARCHAR' THEN 'tool_result' END AS kind,
           CASE WHEN b.type = 'thinking' THEN b.thinking
                WHEN b.type = 'tool_use' THEN b.name || coalesce(' ' || CAST(b.input AS VARCHAR), '')
                WHEN b.type = 'tool_result' THEN json_extract_string(b.content, '$')
                ELSE b.text END AS text
    FROM src_parts
    UNION ALL
    SELECT src_parts.filename, src_parts.n, src_parts.id, outer_index, i.key::BIGINT + 1 AS inner_index,
           'tool_result' AS kind, i.value->>'text' AS text
    FROM src_parts, json_each(b.content) i
    WHERE src_parts.type = 'user' AND b.type = 'tool_result' AND json_type(b.content) = 'ARRAY'
          AND i.value->>'type' = 'text'
    UNION ALL
    SELECT filename, n, id, 0 AS outer_index, 0 AS inner_index, kind, text FROM src_queued
    ) x JOIN src_lines l ON l.filename = x.filename AND l.id = x.line_id
        JOIN src_heads h ON h.filename = l.filename AND h.unit = l.unit
    WHERE x.kind IS NOT NULL AND x.text <> ''
), sessions AS (
    SELECT filename, min(timestamp) FILTER (WHERE id IS NOT NULL) AS started,
           arg_min(cwd, timestamp) FILTER (WHERE id IS NOT NULL) AS cwd,
           coalesce(arg_max(customTitle, n) FILTER (WHERE customTitle <> ''),
                    arg_max(aiTitle, n) FILTER (WHERE aiTitle <> '')) AS name
    FROM src_raw GROUP BY filename HAVING count(id) > 0
)
"#;
