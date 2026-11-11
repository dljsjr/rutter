use rutter::duckdb::{query, query_with};
use serde::Deserialize;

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
