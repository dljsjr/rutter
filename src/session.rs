use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::context::{ContextBlock, ContextEntry, ContextWindow, Fork};
use crate::duckdb;

#[derive(Deserialize)]
struct Row {
    id: String,
    timestamp: Option<String>,
    blocks: Option<Vec<Block>>,
    cycle: bool,
    path: Vec<String>,
    children: Vec<String>,
    forked: bool,
    included: bool,
    direction: i8,
}

#[derive(Deserialize)]
struct Block {
    kind: String,
    text: String,
}

fn selected_file(root: &Path, session_id: &str) -> anyhow::Result<PathBuf> {
    let mut selected = None;
    let directories = match fs::read_dir(root) {
        Ok(directories) => directories,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            anyhow::bail!("session {session_id} not found under {}", root.display());
        }
        Err(error) => return Err(error.into()),
    };
    for directory in directories {
        let directory = directory?.path();
        if !directory.is_dir() {
            continue;
        }
        for file in fs::read_dir(directory)? {
            let file = file?.path();
            if file
                .extension()
                .is_some_and(|extension| extension == "jsonl")
                && file.is_file()
            {
                let stem = file.file_stem().unwrap_or_default().to_string_lossy();
                let id = stem.split_once('_').map_or(stem.as_ref(), |(_, id)| id);
                if id == session_id {
                    if selected.is_some() {
                        anyhow::bail!("ambiguous session {session_id}: multiple matching files");
                    }
                    selected = Some(file);
                }
            }
        }
    }
    selected.ok_or_else(|| anyhow::anyhow!("session {session_id} not found"))
}

pub fn context(
    root: &Path,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
) -> anyhow::Result<ContextWindow> {
    let file = selected_file(root, session_id)?;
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
            WHERE id IS NOT NULL AND type <> 'session'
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
            SELECT e.*, 0::BIGINT AS depth, 0::UBIGINT AS collected, [id] AS path, false AS cycle,
                   direction, requested
            FROM entries e, (VALUES (-1, {before}::UBIGINT), (1, {after}::UBIGINT)) limits(direction, requested)
            WHERE id = '{anchor}'
            UNION ALL
            SELECT e.*, w.depth + 1, w.collected + CASE WHEN e.blocks IS NULL THEN 0 ELSE 1 END,
                   list_append(w.path, e.id), list_contains(w.path, e.id), w.direction, w.requested
            FROM walk w JOIN entries e ON (w.direction = -1 AND e.id = w.parentId)
                                      OR (w.direction = 1 AND len(w.children) = 1 AND e.parentId = w.id)
            WHERE w.collected < w.requested AND NOT w.cycle
        )
        SELECT *, direction = 1 AND collected < requested AND len(children) > 1 AS forked,
                  (depth = 0 AND direction = -1) OR (depth > 0 AND blocks IS NOT NULL) AS included
        FROM walk WHERE included OR cycle OR forked
        ORDER BY direction, depth * direction
    "#
    ))?;
    if rows.is_empty() {
        anyhow::bail!("entry {anchor_id} not found in session {session_id}");
    }
    if let Some(row) = rows.iter().find(|row| row.cycle) {
        anyhow::bail!("cycle in session {session_id}: {}", row.path.join(" -> "));
    }
    let ancestors: HashSet<_> = rows
        .iter()
        .filter(|row| row.direction == -1)
        .flat_map(|row| row.path.iter().skip(1))
        .collect();
    if let Some(row) = rows
        .iter()
        .filter(|row| row.direction == 1)
        .find(|row| row.path.iter().skip(1).any(|id| ancestors.contains(id)))
    {
        anyhow::bail!(
            "cycle in session {session_id}: overlapping context paths at {}",
            row.path.join(" -> ")
        );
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
                timestamp: row.timestamp.unwrap_or_default(),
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
