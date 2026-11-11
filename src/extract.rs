use std::collections::HashMap;

use serde::Deserialize;

use crate::block::{Kind, TextBlock};
use crate::duckdb;
use crate::scope::SessionFile;
use crate::time::TimeRange;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    User,
    Assistant,
    #[serde(rename = "toolResult")]
    ToolResult,
    #[serde(rename = "custom_message")]
    CustomMessage,
    Thinking,
    #[serde(rename = "tool_call")]
    ToolCall,
}

#[derive(Deserialize)]
struct Row {
    filename: String,
    id: String,
    timestamp: String,
    role: Role,
    text: String,
}

pub fn text_blocks(files: &[SessionFile], range: &TimeRange) -> anyhow::Result<Vec<TextBlock>> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let paths: Vec<(&str, &str)> = files
        .iter()
        .map(|file| {
            file.path
                .to_str()
                .map(|path| (path, file.session_id.as_str()))
                .ok_or_else(|| {
                    anyhow::anyhow!("session file is not valid UTF-8: {}", file.path.display())
                })
        })
        .collect::<anyhow::Result<_>>()?;
    let session_ids: HashMap<&str, &str> = paths.iter().copied().collect();
    let list = paths
        .iter()
        .map(|(path, _)| format!("'{}'", path.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ");
    let since = range.since.as_ref().map_or_else(String::new, |bound| {
        format!(" AND timestamp >= '{}'", bound.as_str())
    });
    let until = range.until.as_ref().map_or_else(String::new, |bound| {
        format!(" AND timestamp < '{}'", bound.as_str())
    });
    let sql = format!(
        r#"
        SELECT filename, id, timestamp, role, text FROM (
            SELECT filename, id, timestamp,
                   CASE WHEN role = 'assistant' AND b.type = 'thinking' THEN 'thinking'
                        WHEN role = 'assistant' AND b.type = 'toolCall' THEN 'tool_call' ELSE role END AS role,
                   CASE WHEN b.type = 'thinking' THEN b.thinking
                        WHEN b.type = 'toolCall' THEN b.name || coalesce(' ' || CAST(b.arguments AS VARCHAR), '')
                        ELSE b.text END AS text
            FROM (
                SELECT filename, id, timestamp, role,
                       unnest(CASE json_type(content)
                           WHEN 'VARCHAR' THEN [{{'type': 'text', 'text': json_extract_string(content, '$'), 'thinking': NULL, 'name': NULL, 'arguments': NULL::JSON}}]
                           WHEN 'ARRAY' THEN json_transform(content, '[{{"type":"VARCHAR","text":"VARCHAR","thinking":"VARCHAR","name":"VARCHAR","arguments":"JSON"}}]')
                           ELSE [] END) AS b
                FROM (
                SELECT filename, id, timestamp,
                       CASE WHEN type = 'custom_message' THEN 'custom_message' ELSE message.role END AS role,
                       CASE WHEN type = 'custom_message' THEN content ELSE message.content END AS content
                FROM read_json([{list}], columns = {{type: 'VARCHAR', id: 'VARCHAR',
                     timestamp: 'VARCHAR', content: 'JSON', message: 'STRUCT(role VARCHAR, content JSON)'}},
                     format = 'newline_delimited', ignore_errors = true,
                     maximum_object_size = 67108864, filename = true)
                WHERE (type = 'message' AND message.role IN ('user', 'assistant', 'toolResult'))
                   OR type = 'custom_message'
                )
            )
            WHERE b.type = 'text' OR (role = 'assistant' AND b.type IN ('thinking', 'toolCall'))
        ) WHERE text <> ''{since}{until}
    "#
    );
    let rows: Vec<Row> = duckdb::query(&sql)?;
    rows.into_iter()
        .map(|row| {
            let session_id = session_ids
                .get(row.filename.as_str())
                .map(|id| (*id).to_owned())
                .ok_or_else(|| anyhow::anyhow!("duckdb returned unknown file {}", row.filename))?;
            Ok(TextBlock {
                session_id,
                entry_id: row.id,
                timestamp: row.timestamp,
                kind: match row.role {
                    Role::User => Kind::User,
                    Role::Assistant => Kind::Assistant,
                    Role::ToolResult => Kind::ToolResult,
                    Role::CustomMessage => Kind::CustomMessage,
                    Role::Thinking => Kind::Thinking,
                    Role::ToolCall => Kind::ToolCall,
                },
                text: row.text,
            })
        })
        .collect()
}
