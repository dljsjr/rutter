use std::borrow::Cow;
use std::fmt::Write;
use std::io::BufRead;
use std::path::PathBuf;

use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::block::Kind;

use super::{Block, Entry, Environment, Role, Row, SessionRow};

#[derive(Deserialize)]
struct Text<'a>(#[serde(borrow)] Cow<'a, str>);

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

fn varchar(raw: &RawValue) -> Option<Cow<'_, str>> {
    if raw.get().starts_with('"') {
        serde_json::from_str::<Text<'_>>(raw.get())
            .ok()
            .map(|text| text.0)
    } else {
        let mut text = String::new();
        append_json(&mut text, raw)?;
        Some(Cow::Owned(text))
    }
}

// DuckDB writes normalized JSON, preserving object order and duplicate keys.
// Scan the validated raw JSON without building a value tree.
fn append_json(output: &mut String, raw: &RawValue) -> Option<()> {
    let mut rest = raw.get();
    while let Some(&first) = rest.as_bytes().first() {
        match first {
            b' ' | b'\t' | b'\r' | b'\n' => rest = &rest[1..],
            b'"' => {
                let (quoted, needs_decoding) = quoted_string(rest)?;
                if needs_decoding {
                    let Text(text) = serde_json::from_str::<Text<'_>>(quoted).ok()?;
                    write_json_string(output, &text);
                } else {
                    output.push_str(quoted);
                }
                rest = &rest[quoted.len()..];
            }
            b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => {
                let end = rest
                    .find([' ', '\t', '\r', '\n', ',', ']', '}'])
                    .unwrap_or(rest.len());
                let token = &rest[..end];
                if matches!(first, b'-' | b'0'..=b'9') {
                    write_json_number(output, token);
                } else {
                    output.push_str(token);
                }
                rest = &rest[end..];
            }
            b'{' | b'}' | b'[' | b']' | b':' | b',' => {
                output.push(char::from(first));
                rest = &rest[1..];
            }
            _ => return None,
        }
    }
    Some(())
}

fn quoted_string(json: &str) -> Option<(&str, bool)> {
    let mut escaped = false;
    let mut needs_decoding = false;
    for (index, &byte) in json.as_bytes().iter().enumerate().skip(1) {
        if escaped {
            needs_decoding |= matches!(byte, b'u' | b'/');
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            return Some((&json[..=index], needs_decoding));
        }
    }
    None
}

fn write_json_string(output: &mut String, text: &str) {
    output.push('"');
    for character in text.chars() {
        match character {
            '"' => output.push_str(r#"\""#),
            '\\' => output.push_str(r"\\"),
            '\u{8}' => output.push_str(r"\b"),
            '\u{c}' => output.push_str(r"\f"),
            '\n' => output.push_str(r"\n"),
            '\r' => output.push_str(r"\r"),
            '\t' => output.push_str(r"\t"),
            '\0'..='\u{1f}' => {
                let _ = write!(output, "\\u{:04X}", u32::from(character));
            }
            _ => output.push(character),
        }
    }
    output.push('"');
}

fn write_json_number(output: &mut String, token: &str) {
    if token == "-0" {
        output.push('0');
    } else if token.contains(['.', 'e', 'E'])
        && let Ok(number) = token.parse::<f64>()
        && number.is_finite()
    {
        // JSON's shortest decimal rounds ties to even; Rust's Display does not.
        if let Ok(shortest) = serde_json::to_string(&number) {
            write_json_decimal(output, &shortest);
        }
    } else {
        output.push_str(token);
    }
}

fn write_json_decimal(output: &mut String, shortest: &str) {
    let Some((mantissa, exponent)) = shortest.split_once('e') else {
        output.push_str(shortest);
        return;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        output.push_str(shortest);
        return;
    };
    if !(-6..21).contains(&exponent) {
        let _ = write!(output, "{mantissa}e{exponent}");
        return;
    }
    let unsigned = mantissa.strip_prefix('-').unwrap_or(mantissa);
    if unsigned != mantissa {
        output.push('-');
    }
    let digits = unsigned.replace('.', "");
    if exponent < 0 {
        output.push_str("0.");
        output.extend(std::iter::repeat_n('0', (-exponent - 1) as usize));
        output.push_str(&digits);
    } else {
        let whole_digits = exponent as usize + 1;
        if let Some((whole, fraction)) = digits.split_at_checked(whole_digits)
            && !fraction.is_empty()
        {
            let _ = write!(output, "{whole}.{fraction}");
        } else {
            output.push_str(&digits);
            output.extend(std::iter::repeat_n(
                '0',
                whole_digits.saturating_sub(digits.len()),
            ));
            output.push_str(".0");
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

fn object<'a, T: Deserialize<'a>>(raw: &'a RawValue) -> Option<T> {
    let json = raw.get();
    if !json.starts_with('{') {
        return None;
    }
    serde_json::from_str(json).ok()
}

// Serde can skip an unpaired surrogate inside a RawValue or an ignored field.
fn unicode_escapes_are_paired(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut surrogates = memchr::memmem::find_iter(bytes, b"\\u").filter_map(|index| {
        let high = match bytes.get(index + 2..index + 4)? {
            [b'd' | b'D', b'8'..=b'9' | b'a'..=b'b' | b'A'..=b'B'] => true,
            [b'd' | b'D', b'c'..=b'f' | b'C'..=b'F'] => false,
            _ => return None,
        };
        let preceding_slashes = bytes[..index]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\\')
            .count();
        (preceding_slashes % 2 == 0).then_some((index, high))
    });
    while let Some((index, high)) = surrogates.next() {
        if !high || surrogates.next() != Some((index + 6, false)) {
            return false;
        }
    }
    true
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
