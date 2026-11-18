use serde::Deserialize;

use crate::block::{Kind, TextBlock};
use crate::duckdb::{self, FilePlan};
use crate::harness::Harness;
use crate::scope::SessionFile;
use crate::time::TimeRange;

#[derive(Deserialize)]
struct Row {
    filename: String,
    id: String,
    timestamp: String,
    kind: Kind,
    text: String,
}

pub fn text_blocks(
    harness: Harness,
    files: &[SessionFile],
    range: &TimeRange,
) -> anyhow::Result<Vec<TextBlock>> {
    let plan = FilePlan::new(files)?;
    let time = range.sql();
    let rows: Vec<Row> = duckdb::query_files(&plan, |list| {
        let tables = harness.tables(list);
        format!(
            "WITH {tables} SELECT filename, id, timestamp, kind, text FROM blocks WHERE true{time}"
        )
    })?;
    rows.into_iter()
        .map(|row| {
            let session_id = plan.session_id(&row.filename)?;
            Ok(TextBlock {
                session_id,
                entry_id: row.id,
                timestamp: row.timestamp,
                kind: row.kind,
                text: row.text,
            })
        })
        .collect()
}
