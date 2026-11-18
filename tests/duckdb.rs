use rutter::duckdb::{FilePlan, query, query_files_with, query_with};
use rutter::scope::SessionFile;
use serde::Deserialize;

fn listed_file(path: std::path::PathBuf, id: &str) -> SessionFile {
    SessionFile {
        path,
        session_id: id.into(),
        project_dir: None,
        parent: None,
    }
}

fn fake_duckdb(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let program = dir.join("duckdb");
    std::fs::write(
        &program,
        format!("#!/bin/sh\nsql=$(cat)\nprintf '%s\\n' \"$sql\" >> \"$0.sql\"\nprintf x >> \"$0.calls\"\n{body}\n"),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    program
}

#[test]
fn listed_file_that_vanishes_when_opened_is_removed_before_rerunning() {
    let dir = tempfile::tempdir().unwrap();
    let missing = listed_file(dir.path().join("gone.jsonl"), "gone");
    let real = listed_file(dir.path().join("real.jsonl"), "real");
    std::fs::write(&real.path, "{}").unwrap();
    let program = fake_duckdb(
        dir.path(),
        &format!(
            r#"if [ ! -f "$0.failed" ]; then
                touch "$0.failed"
                printf '%s\n' 'IO Error: Cannot open file "{}": No such file or directory' >&2
                exit 1
            fi
            printf '%s\n' '{{"number":42,"text":"kept"}}'"#,
            missing.path.display()
        ),
    );
    let lists = std::cell::RefCell::new(Vec::new());
    let files = [missing, real];
    let plan = FilePlan::new(&files).unwrap();
    let rows: Vec<Row> = query_files_with(&program, &plan, |list| {
        lists.borrow_mut().push(list.to_owned());
        format!("SELECT * FROM read_text({list})")
    })
    .unwrap();
    assert_eq!(
        rows,
        [Row {
            number: 42,
            text: "kept".into()
        }]
    );
    assert_eq!(lists.borrow().len(), 2);
    assert_eq!(
        lists.borrow()[0],
        format!(
            "['{}', '{}']",
            files[0].path.display(),
            files[1].path.display()
        )
    );
    assert_eq!(
        lists.borrow()[1],
        format!("['{}']", files[1].path.display())
    );
    assert_eq!(
        std::fs::read(program.with_extension("calls")).unwrap(),
        b"xx"
    );
}

#[test]
fn vanished_files_are_retried_at_most_three_times_after_the_first_query() {
    let dir = tempfile::tempdir().unwrap();
    let files: Vec<_> = (0..5)
        .map(|n| {
            listed_file(
                dir.path().join(format!("gone{n}.jsonl")),
                &format!("gone{n}"),
            )
        })
        .collect();
    let cases = files
        .iter()
        .map(|file| {
            format!(
                "*'{}'*) printf '%s\\n' 'IO Error: Cannot open file \"{}\": No such file or directory' >&2; exit 1;;",
                file.path.display(),
                file.path.display(),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let program = fake_duckdb(dir.path(), &format!("case \"$sql\" in\n{cases}\nesac"));
    let plan = FilePlan::new(&files).unwrap();
    let error = query_files_with::<Row>(&program, &plan, |list| {
        format!("SELECT * FROM read_text({list})")
    })
    .unwrap_err();
    assert!(error.to_string().contains("gone3.jsonl"), "{error}");
    assert_eq!(
        std::fs::read(program.with_extension("calls")).unwrap(),
        b"xxxx"
    );
}

#[test]
fn read_json_keeps_real_rows_after_three_missing_files_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let real = listed_file(dir.path().join("real.jsonl"), "real");
    std::fs::write(&real.path, r#"{"type":"kept"}"#).unwrap();
    let mut files: Vec<_> = (0..3)
        .map(|n| {
            listed_file(
                dir.path().join(format!("gone{n}.jsonl")),
                &format!("gone{n}"),
            )
        })
        .collect();
    files.push(real);
    let calls = std::cell::Cell::new(0);
    let plan = FilePlan::new(&files).unwrap();
    let rows: Vec<Row> = query_files_with("duckdb", &plan, |list| {
        calls.set(calls.get() + 1);
        format!("SELECT 7 AS number, type AS text FROM read_json({list}, columns={{type:'VARCHAR'}}, format='newline_delimited')")
    })
    .unwrap();
    assert_eq!(
        rows,
        [Row {
            number: 7,
            text: "kept".into()
        }]
    );
    assert_eq!(calls.get(), 4);
}

#[test]
fn other_query_errors_are_returned_without_retrying() {
    for template in [
        "IO Error: Cannot open file \"__PATH__\": Permission denied",
        "IO Error: No files found that match the pattern \"unlisted.jsonl\"",
        "IO Error: Cannot open file \"unlisted.jsonl\": No such file or directory",
        "Binder Error: missing_column not found",
        "Invalid Input Error: IO Error: Cannot open file \"__PATH__\": No such file or directory",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = listed_file(dir.path().join("gone.jsonl"), "gone");
        let message = template.replace("__PATH__", file.path.to_str().unwrap());
        let program = fake_duckdb(
            dir.path(),
            &format!("printf '%s\\n' '{message}' >&2\nexit 1"),
        );
        let plan = FilePlan::new(std::slice::from_ref(&file)).unwrap();
        let error = query_files_with::<Row>(&program, &plan, |list| {
            format!("SELECT * FROM read_text({list})")
        })
        .unwrap_err();
        assert_eq!(error.to_string(), format!("duckdb failed: {message}\n"));
        assert_eq!(
            std::fs::read(program.with_extension("calls")).unwrap(),
            b"x"
        );
    }
}

#[test]
fn last_vanished_file_returns_no_rows_without_rerunning_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    let file = listed_file(dir.path().join("gone.jsonl"), "gone");
    let program = fake_duckdb(
        dir.path(),
        &format!(
            "printf '%s\\n' 'IO Error: Cannot open file \"{}\": No such file or directory' >&2\nexit 1",
            file.path.display(),
        ),
    );
    let plan = FilePlan::new(std::slice::from_ref(&file)).unwrap();
    let rows: Vec<Row> = query_files_with(&program, &plan, |list| {
        format!("SELECT * FROM read_text({list})")
    })
    .unwrap();
    assert!(rows.is_empty());
    assert_eq!(
        std::fs::read(program.with_extension("calls")).unwrap(),
        b"x"
    );
}

#[derive(Debug, Deserialize, PartialEq)]
struct Row {
    number: i32,
    text: String,
}

#[test]
fn missing_command_error_names_duckdb_and_path() {
    let error = query_with::<Row>("rutter-no-such-duckdb-command", "SELECT 1")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("duckdb") && error.contains("PATH"),
        "{error}"
    );
}

#[test]
fn rejected_select_error_includes_duckdb_message() {
    let error = query::<Row>("SELECT missing_column")
        .unwrap_err()
        .to_string();
    assert!(error.contains("missing_column"), "{error}");
}

#[test]
fn query_returns_long_text_without_truncation() {
    let rows: Vec<Row> = query("SELECT 1 AS number, repeat('é', 300000) AS text").unwrap();
    assert_eq!(rows[0].text, "é".repeat(300000));
}

#[test]
fn concurrent_queries_all_return_every_row() {
    let handles: Vec<_> = (0..32)
        .map(|_| {
            std::thread::spawn(|| {
                query::<Row>("SELECT i AS number, 'test' AS text FROM range(50) AS t(i)")
            })
        })
        .collect();
    for handle in handles {
        assert_eq!(handle.join().unwrap().unwrap().len(), 50);
    }
}

#[test]
fn query_returns_typed_rows_with_escaped_and_unicode_text() {
    let rows: Vec<Row> = query("SELECT 42 AS number, 'line\n''é' AS text").unwrap();
    assert_eq!(
        rows,
        vec![Row {
            number: 42,
            text: "line\n'é".into()
        }]
    );
}

#[test]
fn sql_of_several_megabytes_is_accepted() {
    let padding = "x".repeat(3_000_000);
    let rows: Vec<Row> = query(&format!("SELECT 7 AS number, '{padding}' AS text")).unwrap();
    assert_eq!(rows[0].number, 7);
    assert_eq!(rows[0].text.len(), 3_000_000);
}

#[test]
fn large_sql_and_large_output_do_not_deadlock() {
    let padding = "y".repeat(3_000_000);
    let rows: Vec<Row> = query(&format!(
        "SELECT i AS number, repeat('z', 1000) AS text FROM range(20000) AS t(i) WHERE '{padding}' <> ''"
    ))
    .unwrap();
    assert_eq!(rows.len(), 20000);
}
