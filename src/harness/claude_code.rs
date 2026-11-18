use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::block::Kind;

use super::json::{Text, object, unicode_escapes_are_paired, varchar};
use super::{Block, Entry, Role, Row, SessionRow};

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(rename = "uuid", borrow)]
    id: Option<Text<'a>>,
    #[serde(borrow)]
    timestamp: Option<Text<'a>>,
    #[serde(borrow)]
    message: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Message<'a> {
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Part<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(borrow)]
    text: Option<&'a RawValue>,
}

fn parts<'a>(content: &'a RawValue, mut visit: impl FnMut(Option<Part<'a>>)) {
    struct Parts<F>(F);

    impl<'de, F: FnMut(Option<Part<'de>>)> Visitor<'de> for Parts<F> {
        type Value = ();

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an array of Claude Code content blocks")
        }

        fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
            while let Some(raw) = seq.next_element::<&RawValue>()? {
                (self.0)(object::<Part<'_>>(raw));
            }
            Ok(())
        }
    }

    if content.get().starts_with('[') {
        let _ =
            serde_json::Deserializer::from_str(content.get()).deserialize_seq(Parts(&mut visit));
    }
}

#[derive(Default)]
pub(super) struct Reader;

impl Reader {
    pub(super) fn line(&mut self, line: &str, visit: &mut impl FnMut(Row<'_>)) {
        if !line.trim_start().starts_with('{') || !unicode_escapes_are_paired(line) {
            return;
        }
        let Ok(line) = serde_json::from_str::<Line<'_>>(line) else {
            return;
        };
        let (Some(Text(id)), Some(Text(timestamp))) = (line.id, line.timestamp) else {
            return;
        };
        let content = line
            .message
            .and_then(object::<Message<'_>>)
            .and_then(|m| m.content);
        let kind = match line.kind.as_ref().map(|text| text.0.as_ref()) {
            Some("user") => Some((Role::User, Kind::User)),
            Some("assistant") => Some((Role::Assistant, Kind::Assistant)),
            _ => None,
        };
        visit(Row::Entry(Entry {
            id: &id,
            parent_id: None,
            timestamp: &timestamp,
            role: kind.map(|(role, _)| role),
        }));
        if let (Some((_, kind)), Some(content)) = (kind, content) {
            let mut ordinal = 0u32;
            let mut emit = |kind, text: &str| {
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
            };
            if content.get().starts_with('"')
                && let Some(text) = varchar(content)
            {
                emit(kind, &text);
            } else {
                parts(content, |part| {
                    if let Some(part) = part
                        && part.kind.as_ref().is_some_and(|text| text.0 == "text")
                        && let Some(text) = part.text.and_then(varchar)
                    {
                        emit(kind, &text);
                    }
                });
            }
        }
    }

    pub(super) fn session(self) -> Option<SessionRow> {
        None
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
