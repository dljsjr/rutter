use std::path::PathBuf;

use serde::Deserialize;

use crate::context::{ContextBlock, ContextEntry, ContextWindow, Fork};
use crate::duckdb;
use crate::scope::{self, Source};

#[derive(Deserialize)]
struct Row {
    id: String,
    timestamp: String,
    blocks: Option<Vec<Block>>,
    children: Vec<String>,
    forked: bool,
    included: bool,
}

#[derive(Deserialize)]
struct Block {
    kind: String,
    text: String,
}

fn selected_file(source: &Source, session_id: &str) -> anyhow::Result<PathBuf> {
    let mut matching = scope::list(source)?
        .into_iter()
        .filter(|file| file.session_id == session_id);
    match (matching.next(), matching.next()) {
        (Some(file), None) => Ok(file.path),
        (Some(_), Some(_)) => {
            anyhow::bail!("ambiguous session {session_id}: multiple matching files")
        }
        (None, _) => anyhow::bail!(
            "session {session_id} not found under {}",
            source.path().display()
        ),
    }
}

pub fn context(
    source: &Source,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
) -> anyhow::Result<ContextWindow> {
    let file = selected_file(source, session_id)?;
    let path = file
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("session path is not valid UTF-8: {}", file.display()))?
        .replace('\'', "''");
    let anchor = anchor_id.replace('\'', "''");
    let rows: Vec<Row> = duckdb::query(&format!(
        r#"
        WITH RECURSIVE source AS (
            SELECT id, parentId, timestamp,
                   CASE WHEN type = 'custom_message' THEN 'custom_message'
                        WHEN type = 'message' AND message.role = 'toolResult' THEN 'tool_result'
                        WHEN type = 'message' THEN message.role END AS role,
                   CASE WHEN type = 'custom_message' THEN content ELSE message.content END AS content
            FROM read_json('{path}', columns = {{type:'VARCHAR', id:'VARCHAR', parentId:'VARCHAR', timestamp:'VARCHAR', content:'JSON', message:'STRUCT(role VARCHAR, content JSON)'}},  format='newline_delimited', ignore_errors=true, maximum_object_size=67108864)
            WHERE type <> 'session'
        ), pieces AS (
            SELECT source.id, j.id AS ordinal,
                   CASE WHEN role = 'assistant' AND j.value->>'type' = 'thinking' THEN 'thinking'
                        WHEN role = 'assistant' AND j.value->>'type' = 'toolCall' THEN 'tool_call'
                        ELSE role END AS kind,
                   CASE WHEN j.value->>'type' = 'thinking' THEN j.value->>'thinking'
                        WHEN j.value->>'type' = 'toolCall' THEN (j.value->>'name') || coalesce(' ' || nullif(CAST(j.value->'arguments' AS VARCHAR), 'null'), '')
                        ELSE j.value->>'text' END AS text
            FROM source, json_each(CASE json_type(content)
                WHEN 'VARCHAR' THEN json_array({{'type':'text', 'text':json_extract_string(content, '$')}})
                WHEN 'ARRAY' THEN content ELSE '[]'::JSON END) j
            WHERE (role IN ('user', 'assistant', 'tool_result', 'custom_message') AND j.value->>'type' = 'text')
               OR (role = 'assistant' AND j.value->>'type' IN ('thinking', 'toolCall'))
        ), grouped AS (
            SELECT id, list({{'kind':kind, 'text':text}} ORDER BY ordinal) AS blocks
            FROM pieces WHERE text <> '' GROUP BY id
        ), child_ids AS (
            SELECT parentId, list(id ORDER BY id) AS children FROM source GROUP BY parentId
        ), entries AS (
            SELECT source.id, source.parentId, timestamp, blocks, coalesce(children, []) AS children
            FROM source LEFT JOIN grouped USING (id) LEFT JOIN child_ids ON source.id = child_ids.parentId
        ), walk AS (
            SELECT e.*, 0::BIGINT AS depth, 0::UBIGINT AS collected,
                   direction, requested
            FROM entries e, (VALUES (-1, {before}::UBIGINT), (1, {after}::UBIGINT)) limits(direction, requested)
            WHERE id = '{anchor}'
            UNION ALL
            SELECT e.*, w.depth + 1, w.collected + CASE WHEN e.blocks IS NULL THEN 0 ELSE 1 END,
                   w.direction, w.requested
            FROM walk w JOIN entries e ON (w.direction = -1 AND e.id = w.parentId)
                                      OR (w.direction = 1 AND len(w.children) = 1 AND e.parentId = w.id)
            WHERE w.collected < w.requested
        )
        SELECT *, direction = 1 AND collected < requested AND len(children) > 1 AS forked,
                  (depth = 0 AND direction = -1) OR (depth > 0 AND blocks IS NOT NULL) AS included
        FROM walk WHERE included OR forked
        ORDER BY direction, depth * direction
    "#
    ))?;
    if rows.is_empty() {
        anyhow::bail!("entry {anchor_id} not found in session {session_id}");
    }
    let fork = rows.iter().find(|row| row.forked).map(|row| Fork {
        entry_id: row.id.clone(),
        children: row.children.clone(),
    });
    let entries = rows
        .into_iter()
        .filter(|row| row.included)
        .map(|row| {
            Ok(ContextEntry {
                id: row.id,
                timestamp: row.timestamp,
                blocks: row
                    .blocks
                    .unwrap_or_default()
                    .into_iter()
                    .map(|block| {
                        Ok(ContextBlock {
                            kind: block.kind.parse().map_err(anyhow::Error::msg)?,
                            text: block.text,
                        })
                    })
                    .collect::<anyhow::Result<_>>()?,
            })
        })
        .collect::<anyhow::Result<_>>()?;
    Ok(ContextWindow {
        session_id: session_id.into(),
        anchor_id: anchor_id.into(),
        entries,
        fork,
    })
}
