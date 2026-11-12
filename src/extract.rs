use serde::Deserialize;

use crate::block::TextBlock;
use crate::duckdb;
use crate::harness::Harness;
use crate::scope::{FileList, SessionFile};
use crate::time::TimeRange;

#[derive(Deserialize)]
struct Row {
    filename: String,
    id: String,
    timestamp: String,
    kind: String,
    text: String,
}

pub fn text_blocks(
    harness: Harness,
    files: &[SessionFile],
    range: &TimeRange,
) -> anyhow::Result<Vec<TextBlock>> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let files = FileList::new(files)?;
    let tables = harness.tables(files.sql());
    let time = range.sql();
    let sql = format!(
        "WITH {tables} SELECT filename, id, timestamp, kind, text FROM blocks WHERE true{time}"
    );
    let rows: Vec<Row> = duckdb::query(&sql)?;
    rows.into_iter()
        .map(|row| {
            let session_id = files.session_id(&row.filename)?;
            Ok(TextBlock {
                session_id,
                entry_id: row.id,
                timestamp: row.timestamp,
                kind: row.kind.parse().map_err(anyhow::Error::msg)?,
                text: row.text,
            })
        })
        .collect()
}
