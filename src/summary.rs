use serde::Deserialize;

use crate::{
    duckdb,
    harness::Harness,
    scope::{FileList, SessionFile},
    time::TimeRange,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub session_id: String,
    pub started: String,
    pub cwd: String,
    pub name: Option<String>,
    pub last_activity: String,
    pub last_entry_id: String,
    pub user_messages: usize,
    pub assistant_messages: usize,
    pub first_user_text: Option<String>,
}

#[derive(Deserialize)]
struct Row {
    filename: String,
    name: Option<String>,
    started: String,
    cwd: String,
    last_activity: String,
    last_entry_id: String,
    user_messages: usize,
    assistant_messages: usize,
    first_user_text: Option<String>,
}

pub fn summaries(
    harness: Harness,
    files: &[SessionFile],
    range: &TimeRange,
) -> anyhow::Result<Vec<SessionSummary>> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let time = range.sql();
    let rows: Vec<Row> = duckdb::query_files(files, |list| {
        let tables = harness.tables(list);
        format!(
            r#"
        WITH {tables}, body AS (
            SELECT * FROM entries WHERE true{time}
        ), stats AS (
            SELECT filename, max(timestamp) AS last_activity,
                   arg_max(id, (timestamp, id)) FILTER (WHERE id NOT IN (
                       SELECT parent_id FROM body p
                       WHERE p.filename = body.filename AND p.parent_id IS NOT NULL
                   )) AS last_entry_id,
                   count(*) FILTER (WHERE role = 'user') AS user_messages,
                   count(*) FILTER (WHERE role = 'assistant') AS assistant_messages,
                   arg_min(id, (timestamp, id)) FILTER (WHERE role = 'user') AS first_user_id
            FROM body GROUP BY filename
        )
        SELECT filename, started, cwd, name, last_activity, last_entry_id, user_messages, assistant_messages,
               (SELECT left(text, 1000) FROM blocks b
                WHERE b.filename = stats.filename AND b.id = stats.first_user_id AND b.kind = 'user'
                ORDER BY ordinal LIMIT 1) AS first_user_text
        FROM stats JOIN sessions USING (filename)
    "#
        )
    })?;
    let files = FileList::new(files)?;
    let mut summaries = rows
        .into_iter()
        .map(|row| {
            let session_id = files.session_id(&row.filename)?;
            Ok(SessionSummary {
                session_id,
                started: row.started,
                cwd: row.cwd,
                name: row.name,
                last_activity: row.last_activity,
                last_entry_id: row.last_entry_id,
                user_messages: row.user_messages,
                assistant_messages: row.assistant_messages,
                first_user_text: row.first_user_text,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    summaries.sort_by(|a, b| {
        b.last_activity
            .cmp(&a.last_activity)
            .then_with(|| a.session_id.cmp(&b.session_id))
    });
    Ok(summaries)
}
