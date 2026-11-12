use rutter::duckdb::query;
use rutter::harness::Harness;
use rutter::scope::{FileList, Location, Source, list};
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
    let files = FileList::new(&files).unwrap();
    let tables = Harness::Pi.tables(files.sql());
    let rows: Vec<Row> = query(&format!("WITH {tables} SELECT filename FROM sessions")).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].filename.ends_with("full.jsonl"));
}
