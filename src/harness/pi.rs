use std::io::BufRead;
use std::path::PathBuf;

use super::Environment;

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
