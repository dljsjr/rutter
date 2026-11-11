use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;

use crate::block::{Kind, TextBlock};
use crate::duckdb;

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
    id: Option<String>,
    timestamp: Option<String>,
    role: Role,
    text: String,
}

fn has_session_file(root: &Path) -> io::Result<bool> {
    let directories = match fs::read_dir(root) {
        Ok(directories) => directories,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    for directory in directories {
        let directory = directory?.path();
        if !directory.is_dir() {
            continue;
        }
        for file in fs::read_dir(directory)? {
            let file = file?.path();
            if file
                .file_name()
                .is_some_and(|name| name.as_encoded_bytes().ends_with(b".jsonl"))
                && file.is_file()
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub fn text_blocks(root: &Path) -> anyhow::Result<Vec<TextBlock>> {
    if !has_session_file(root)? {
        anyhow::bail!("no session files under {}", root.display());
    }
    let root = root.to_str().ok_or_else(|| {
        anyhow::anyhow!("session directory is not valid UTF-8: {}", root.display())
    })?;
    let pattern = format!("{}/*/*.jsonl", root.trim_end_matches('/')).replace('\'', "''");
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
                FROM read_json('{pattern}', columns = {{type: 'VARCHAR', id: 'VARCHAR',
                     timestamp: 'VARCHAR', content: 'JSON', message: 'STRUCT(role VARCHAR, content JSON)'}},
                     format = 'newline_delimited', ignore_errors = true,
                     maximum_object_size = 67108864, filename = true)
                WHERE (type = 'message' AND message.role IN ('user', 'assistant', 'toolResult'))
                   OR type = 'custom_message'
                )
            )
            WHERE b.type = 'text' OR (role = 'assistant' AND b.type IN ('thinking', 'toolCall'))
        ) WHERE text <> ''
    "#
    );
    let rows: Vec<Row> = duckdb::query(&sql)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let stem = Path::new(&row.filename)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let session_id = stem
                .split_once('_')
                .map_or(stem.as_ref(), |(_, id)| id)
                .to_owned();
            TextBlock {
                session_id,
                entry_id: row.id.unwrap_or_default(),
                timestamp: row.timestamp.unwrap_or_default(),
                kind: match row.role {
                    Role::User => Kind::User,
                    Role::Assistant => Kind::Assistant,
                    Role::ToolResult => Kind::ToolResult,
                    Role::CustomMessage => Kind::CustomMessage,
                    Role::Thinking => Kind::Thinking,
                    Role::ToolCall => Kind::ToolCall,
                },
                text: row.text,
            }
        })
        .collect())
}
