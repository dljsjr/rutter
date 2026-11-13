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
    let files = if session_id.contains('/') {
        scope::list_nested(source)?
    } else {
        scope::list(source)?
    };
    let mut matching = files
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
    let tables = source.harness.tables(&format!("['{path}']"));
    let anchor = anchor_id.replace('\'', "''");
    let rows: Vec<Row> = duckdb::query(&format!(
        r#"
        WITH RECURSIVE {tables}, grouped AS (
            SELECT id, list({{'kind':kind, 'text':text}} ORDER BY ordinal) AS blocks
            FROM blocks GROUP BY id
        ), child_ids AS (
            SELECT parent_id, list(id ORDER BY id) AS children FROM entries GROUP BY parent_id
        ), walk_entries AS (
            SELECT entries.id, entries.parent_id, timestamp, blocks, coalesce(children, []) AS children
            FROM entries LEFT JOIN grouped USING (id) LEFT JOIN child_ids ON entries.id = child_ids.parent_id
        ), walk AS (
            SELECT e.*, 0::BIGINT AS depth, 0::UBIGINT AS collected,
                   direction, requested
            FROM walk_entries e, (VALUES (-1, {before}::UBIGINT), (1, {after}::UBIGINT)) limits(direction, requested)
            WHERE id = '{anchor}'
            UNION ALL
            SELECT e.*, w.depth + 1, w.collected + CASE WHEN e.blocks IS NULL THEN 0 ELSE 1 END,
                   w.direction, w.requested
            FROM walk w JOIN walk_entries e ON (w.direction = -1 AND e.id = w.parent_id)
                                      OR (w.direction = 1 AND len(w.children) = 1 AND e.parent_id = w.id)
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
