use serde::Deserialize;

use crate::{
    duckdb,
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

pub fn summaries(files: &[SessionFile], range: &TimeRange) -> anyhow::Result<Vec<SessionSummary>> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let files = FileList::new(files)?;
    let list = files.sql();
    let time = range.sql();
    let sql = format!(
        r#"
        WITH entries AS (
            SELECT filename, type, id, parentId, timestamp, cwd, name,
                   message.role AS role, message.content AS content
            FROM read_json({list}, columns = {{type: 'VARCHAR', id: 'VARCHAR',
                 parentId: 'VARCHAR', timestamp: 'VARCHAR', cwd: 'VARCHAR', name: 'VARCHAR',
                 message: 'STRUCT(role VARCHAR, content JSON)'}},
                 format = 'newline_delimited', ignore_errors = true,
                 maximum_object_size = 67108864, filename = true)
        ), header AS (
            SELECT filename, timestamp AS started, cwd FROM entries WHERE type = 'session'
        ), names AS (
            SELECT filename, nullif(arg_max(name, timestamp), '') AS name
            FROM entries WHERE type = 'session_info' GROUP BY filename
        ), body AS (
            SELECT * FROM entries WHERE type <> 'session'{time}
        ), stats AS (
            SELECT filename, max(timestamp) AS last_activity,
                   arg_max(id, timestamp) FILTER (WHERE id NOT IN (
                       SELECT parentId FROM body p
                       WHERE p.filename = body.filename AND p.parentId IS NOT NULL
                   )) AS last_entry_id,
                   count(*) FILTER (WHERE type = 'message' AND role = 'user') AS user_messages,
                   count(*) FILTER (WHERE type = 'message' AND role = 'assistant') AS assistant_messages,
                   arg_min(content, timestamp) FILTER (WHERE type = 'message' AND role = 'user') AS first_user
            FROM body GROUP BY filename
        )
        SELECT filename, started, cwd, name, last_activity, last_entry_id, user_messages, assistant_messages,
               left(CASE json_type(first_user)
                   WHEN 'VARCHAR' THEN json_extract_string(first_user, '$')
                   WHEN 'ARRAY' THEN (SELECT b.value->>'text' FROM json_each(first_user) b
                                      WHERE b.value->>'type' = 'text' ORDER BY b.id LIMIT 1)
               END, 1000) AS first_user_text
        FROM stats LEFT JOIN header USING (filename) LEFT JOIN names USING (filename)
    "#
    );
    let rows: Vec<Row> = duckdb::query(&sql)?;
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
