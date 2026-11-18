use std::borrow::Cow;
use std::io::BufRead;
use std::path::PathBuf;

use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::block::Kind;

use super::{Block, Entry, Environment, Role, Row, SessionRow};

use super::json::{Text, append_json, object, unicode_escapes_are_paired, varchar};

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
}

#[derive(Default, Deserialize)]
struct Message<'a> {
    #[serde(borrow)]
    role: Option<Text<'a>>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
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
    name: Option<&'a RawValue>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
}

impl<'a> ContentBlock<'a> {
    fn text(self, kind: Kind) -> Option<(Kind, Cow<'a, str>)> {
        match self.kind.0.as_ref() {
            "text" => Some((kind, varchar(self.text?)?)),
            "thinking" if kind == Kind::Assistant => {
                Some((Kind::Thinking, varchar(self.thinking?)?))
            }
            "toolCall" if kind == Kind::Assistant => {
                let name = varchar(self.name?)?;
                let Some(arguments) = self.arguments else {
                    return Some((Kind::ToolCall, name));
                };
                let mut text = name.into_owned();
                text.push(' ');
                append_json(&mut text, arguments)?;
                Some((Kind::ToolCall, Cow::Owned(text)))
            }
            _ => None,
        }
    }
}

fn content_blocks(content: &RawValue, kind: Kind, mut emit: impl FnMut(Kind, &str)) {
    struct Blocks<F>(Kind, F);

    impl<'de, F: FnMut(Kind, &str)> Visitor<'de> for Blocks<F> {
        type Value = ();

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an array of pi content blocks")
        }

        fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
            while let Some(raw) = seq.next_element::<&RawValue>()? {
                if let Some((kind, text)) =
                    object::<ContentBlock<'_>>(raw).and_then(|block| block.text(self.0))
                {
                    (self.1)(kind, &text);
                }
            }
            Ok(())
        }
    }

    let json = content.get();
    if json.starts_with('[') {
        // RawValue has already checked the array syntax.
        let _ = serde_json::Deserializer::from_str(json).deserialize_seq(Blocks(kind, emit));
    } else if json.starts_with('"')
        && let Ok(Text(text)) = serde_json::from_str::<Text<'_>>(json)
    {
        emit(kind, &text);
    }
}

#[derive(Default)]
pub(super) struct Reader {
    header: Option<SessionRow>,
    latest_name: Option<(String, String)>,
    has_entry: bool,
}

impl Reader {
    pub(super) fn line(&mut self, line: &str, visit: &mut impl FnMut(Row<'_>)) {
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
        let (role, blocks) = match line.kind.0.as_ref() {
            "message" => {
                let message = line
                    .message
                    .and_then(object::<Message<'_>>)
                    .unwrap_or_default();
                match message.role.as_ref().map(|text| text.0.as_ref()) {
                    Some("user") => (Some(Role::User), Some((Kind::User, message.content))),
                    Some("assistant") => (
                        Some(Role::Assistant),
                        Some((Kind::Assistant, message.content)),
                    ),
                    Some("toolResult") => (None, Some((Kind::ToolResult, message.content))),
                    _ => (None, None),
                }
            }
            "custom_message" => (None, Some((Kind::CustomMessage, line.content))),
            _ => (None, None),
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
        visit(Row::Entry(Entry {
            id: &id,
            parent_id: line.parent_id.as_ref().map(|text| text.0.as_ref()),
            timestamp: &timestamp,
            role,
        }));
        if let Some((kind, Some(content))) = blocks {
            let mut ordinal = 0u32;
            content_blocks(content, kind, |kind, text| {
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
                    }));
                }
            });
        }
    }

    pub(super) fn session(self) -> Option<SessionRow> {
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

#[derive(serde::Deserialize)]
struct LinkEntry {
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "customType")]
    custom_type: Option<String>,
    data: Option<LinkData>,
}

#[derive(serde::Deserialize)]
struct LinkData {
    #[serde(rename = "ccSessionId")]
    session_id: String,
}

pub fn linked_claude_code_sessions(path: &std::path::Path) -> anyhow::Result<Vec<String>> {
    let file = std::fs::File::open(path)?;
    let mut ids = Vec::new();
    for line in std::io::BufReader::new(file).split(b'\n') {
        let line = line?;
        let Ok(line) = std::str::from_utf8(&line) else {
            continue;
        };
        let Ok(entry) = serde_json::from_str::<LinkEntry>(line) else {
            continue;
        };
        if entry.kind == "custom"
            && entry.custom_type.as_deref() == Some("pccp/cc-session")
            && let Some(data) = entry.data
            && !ids.contains(&data.session_id)
        {
            ids.push(data.session_id);
        }
    }
    Ok(ids)
}

pub fn tables(files: &str) -> String {
    format!(
        r#"
        src_raw AS (
            SELECT filename, type, id, parentId, timestamp, cwd, name, message.role AS role,
                   CASE WHEN type = 'custom_message' THEN content ELSE message.content END AS content
            FROM read_json({files}, columns = {{type: 'VARCHAR', id: 'VARCHAR', parentId: 'VARCHAR',
                 timestamp: 'VARCHAR', cwd: 'VARCHAR', name: 'VARCHAR', content: 'JSON',
                 message: 'STRUCT(role VARCHAR, content JSON)'}},
                 format = 'newline_delimited', ignore_errors = true,
                 maximum_object_size = 67108864, filename = true)
        ), entries AS (
            SELECT filename, id, parentId AS parent_id, timestamp,
                   CASE WHEN type = 'message' AND role IN ('user', 'assistant') THEN role END AS role
            FROM src_raw WHERE type <> 'session'
        ), blocks AS (
            SELECT filename, id, timestamp, ordinal, kind, text FROM (
                SELECT filename, id, timestamp, ordinal,
                       CASE WHEN kind = 'assistant' AND b.type = 'thinking' THEN 'thinking'
                            WHEN kind = 'assistant' AND b.type = 'toolCall' THEN 'tool_call' ELSE kind END AS kind,
                       CASE WHEN b.type = 'thinking' THEN b.thinking
                            WHEN b.type = 'toolCall' THEN b.name || coalesce(' ' || CAST(b.arguments AS VARCHAR), '')
                            ELSE b.text END AS text,
                       b.type AS block_type, kind AS entry_kind
                FROM (
                    SELECT filename, id, timestamp, kind, unnest(list) AS b, generate_subscripts(list, 1) AS ordinal
                    FROM (
                        SELECT filename, id, timestamp,
                               CASE WHEN type = 'custom_message' THEN 'custom_message'
                                    WHEN role = 'toolResult' THEN 'tool_result' ELSE role END AS kind,
                               CASE json_type(content)
                                   WHEN 'VARCHAR' THEN [{{'type': 'text', 'text': json_extract_string(content, '$'), 'thinking': NULL, 'name': NULL, 'arguments': NULL::JSON}}]
                                   WHEN 'ARRAY' THEN json_transform(content, '[{{"type":"VARCHAR","text":"VARCHAR","thinking":"VARCHAR","name":"VARCHAR","arguments":"JSON"}}]')
                                   ELSE [] END AS list
                        FROM src_raw
                        WHERE (type = 'message' AND role IN ('user', 'assistant', 'toolResult')) OR type = 'custom_message'
                    )
                )
            ) WHERE (block_type = 'text' OR (entry_kind = 'assistant' AND block_type IN ('thinking', 'toolCall'))) AND text <> ''
        ), sessions AS (
            SELECT filename, timestamp AS started, cwd,
                   (SELECT nullif(arg_max(name, timestamp), '') FROM src_raw n
                    WHERE n.filename = src_raw.filename AND n.type = 'session_info') AS name
            FROM src_raw WHERE type = 'session'
              AND EXISTS (SELECT 1 FROM entries e WHERE e.filename = src_raw.filename)
        )
        "#
    )
}
