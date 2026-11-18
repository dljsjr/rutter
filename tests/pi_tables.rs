use rutter::duckdb::{FilePlan, query};
use rutter::harness::Harness;
use rutter::scope::{Location, Source, list};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Row {
    filename: String,
}

#[test]
fn a_file_with_only_a_header_gives_no_sessions_row() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    let header = r#"{"type":"session","version":3,"id":"s","timestamp":"2026-01-01T09:00:00.000Z","cwd":"/work"}"#;
    std::fs::write(folder.join("empty.jsonl"), format!("{header}\n")).unwrap();
    std::fs::write(
        folder.join("full.jsonl"),
        format!(
            "{header}\n{}\n",
            r#"{"type":"message","id":"u","parentId":null,"timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"hello"}}"#
        ),
    )
    .unwrap();
    let files = list(&Source {
        harness: Harness::Pi,
        location: Location::Root(root.path().to_path_buf()),
    })
    .unwrap();
    let plan = FilePlan::new(&files).unwrap();
    let tables = Harness::Pi.tables(&plan.sql());
    let rows: Vec<Row> = query(&format!("WITH {tables} SELECT filename FROM sessions")).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].filename.ends_with("full.jsonl"));
}

const NESTED_ID: &str = "aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f";

fn nested_files() -> Vec<rutter::scope::SessionFile> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sessions");
    rutter::scope::list_nested(&Source {
        harness: Harness::Pi,
        location: Location::Root(root),
    })
    .unwrap()
    .into_iter()
    .filter(|file| file.session_id == NESTED_ID)
    .collect()
}

fn nested<T: serde::de::DeserializeOwned>(select: &str) -> Vec<(String, T)> {
    let files = nested_files();
    assert_eq!(files.len(), 1);
    let plan = FilePlan::new(&files).unwrap();
    let tables = Harness::Pi.tables(&plan.sql());
    let rows: Vec<serde_json::Value> = query(&format!("WITH {tables} {select}")).unwrap();
    rows.into_iter()
        .map(|row| {
            let filename = row["filename"].as_str().unwrap();
            (
                plan.session_id(filename).unwrap(),
                serde_json::from_value(row).unwrap(),
            )
        })
        .collect()
}

#[derive(Debug, Deserialize, PartialEq)]
struct EntryRow {
    id: String,
    parent_id: Option<String>,
    timestamp: String,
    role: Option<String>,
}

#[test]
fn nested_file_gives_its_entry_under_the_nested_id() {
    let rows: Vec<(String, EntryRow)> =
        nested("SELECT filename, id, parent_id, timestamp, role FROM entries");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, NESTED_ID);
    assert_eq!(
        rows[0].1,
        EntryRow {
            id: "c1".into(),
            parent_id: None,
            timestamp: "2026-01-03T09:00:01.000Z".into(),
            role: Some("user".into()),
        }
    );
}

#[derive(Debug, Deserialize, PartialEq)]
struct BlockRow {
    id: String,
    ordinal: i64,
    kind: String,
    text: String,
}

#[test]
fn nested_file_gives_its_marker_block_under_the_nested_id() {
    let rows: Vec<(String, BlockRow)> =
        nested("SELECT filename, id, ordinal, kind, text FROM blocks");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, NESTED_ID);
    assert_eq!(
        rows[0].1,
        BlockRow {
            id: "c1".into(),
            ordinal: 1,
            kind: "user".into(),
            text: "markersubagent".into(),
        }
    );
}

#[derive(Debug, Deserialize, PartialEq)]
struct SessionRow {
    started: String,
    cwd: String,
    name: Option<String>,
}

#[test]
fn nested_file_gives_a_sessions_row_with_its_own_header_time_and_cwd() {
    let rows: Vec<(String, SessionRow)> =
        nested("SELECT filename, started, cwd, name FROM sessions");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, NESTED_ID);
    assert_eq!(
        rows[0].1,
        SessionRow {
            started: "2026-01-03T09:00:00.000Z".into(),
            cwd: "/Users/me/proj/a".into(),
            name: None,
        }
    );
}

#[test]
fn nested_file_summary_has_the_nested_id_counts_and_last_entry() {
    let summaries = rutter::summary::summaries(
        Harness::Pi,
        &nested_files(),
        &rutter::time::TimeRange::default(),
    )
    .unwrap();
    assert_eq!(summaries.len(), 1);
    let summary = &summaries[0];
    assert_eq!(summary.session_id, NESTED_ID);
    assert_eq!(summary.started, "2026-01-03T09:00:00.000Z");
    assert_eq!(summary.cwd, "/Users/me/proj/a");
    assert_eq!(summary.user_messages, 1);
    assert_eq!(summary.assistant_messages, 0);
    assert_eq!(summary.last_entry_id, "c1");
    assert_eq!(summary.last_activity, "2026-01-03T09:00:01.000Z");
    assert_eq!(summary.first_user_text.as_deref(), Some("markersubagent"));
}

#[test]
fn nested_file_is_a_session_apart_from_its_parent_although_its_header_has_its_own_id() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sessions");
    let files = rutter::scope::list_nested(&Source {
        harness: Harness::Pi,
        location: Location::Root(root),
    })
    .unwrap();
    let plan = FilePlan::new(&files).unwrap();
    let tables = Harness::Pi.tables(&plan.sql());
    let rows: Vec<Row> = query(&format!("WITH {tables} SELECT filename FROM sessions")).unwrap();
    let mut ids: Vec<String> = rows
        .iter()
        .map(|row| plan.session_id(&row.filename).unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "aaaaaaaa-0000-4000-8000-000000000001",
            NESTED_ID,
            "bbbbbbbb-0000-4000-8000-000000000002"
        ]
    );
}
