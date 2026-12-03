use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::{assert_usage_error, json_document, scrubbed_command};

fn row_a() -> Value {
    json!({
        "session_id": "aaaaaaaa-0000-4000-8000-000000000001",
        "last_activity": "2026-01-02T09:01:05.000Z",
        "last_entry_id": "a15",
        "started": "2026-01-01T09:00:00.000Z",
        "cwd": "/Users/me/proj/a",
        "name": null,
        "user_messages": 5,
        "assistant_messages": 3,
        "first_user_snippet": "Amber garden plans grow."
    })
}

fn row_b() -> Value {
    json!({
        "session_id": "bbbbbbbb-0000-4000-8000-000000000002",
        "last_activity": "2026-01-02T09:00:13.000Z",
        "last_entry_id": "b13",
        "started": "2026-01-02T09:00:00.000Z",
        "cwd": "/Users/me/proj/b",
        "name": null,
        "user_messages": 3,
        "assistant_messages": 5,
        "first_user_snippet": "Shared ORCHARD meadow."
    })
}

/// The `scope` object of a pi document over `sessions` selected files, with
/// `fields` in place of the defaults.
fn scope(sessions: usize, fields: Value) -> Value {
    let mut scope = json!({
        "sessions": sessions,
        "harness": "pi",
        "project": null,
        "exclude_projects": [],
        "session": null,
        "since": null,
        "until": null,
        "nested": false,
        "active_excluded": false
    });
    for (key, value) in fields.as_object().unwrap() {
        scope[key] = value.clone();
    }
    scope
}

fn document(sessions: Vec<Value>, total: usize, scope: Value) -> Value {
    json!({
        "schema_version": 1,
        "sessions": sessions,
        "total": total,
        "scope": scope
    })
}

fn command() -> Command {
    scrubbed_command()
}

fn fixture_listing() -> Command {
    let mut command = command();
    command.args(["--root", "fixtures/sessions", "sessions"]);
    command
}

fn json_listing(options: &[&str]) -> Value {
    json_document(fixture_listing().args(options))
}

fn toon_document(command: &mut Command) -> Value {
    let output = command.arg("--format=toon").assert().success().stderr("");
    let text = std::str::from_utf8(&output.get_output().stdout).unwrap();
    toon_format::decode_default(text).unwrap()
}

fn json_listing_of(directory: &std::path::Path) -> Value {
    json_document(
        command()
            .arg("--session-dir")
            .arg(directory)
            .arg("sessions"),
    )
}

/// Requires a runtime error: exit status 1, nothing on standard output and a
/// message on standard error, which it returns.
fn assert_runtime_error(command: &mut Command) -> Vec<u8> {
    let output = command.assert().code(1).stdout("");
    let stderr = output.get_output().stderr.clone();
    assert!(!stderr.is_empty(), "a runtime error explains itself");
    stderr
}

#[test]
fn json_listing_prints_the_exact_versioned_document_for_the_newest_session() {
    assert_eq!(
        json_listing(&["--limit", "1"]),
        document(vec![row_a()], 2, scope(2, json!({})))
    );
}

#[test]
fn toon_listing_decodes_to_the_exact_versioned_document_for_the_newest_session() {
    assert_eq!(
        toon_document(fixture_listing().args(["--limit", "1"])),
        document(vec![row_a()], 2, scope(2, json!({})))
    );
}

#[test]
fn json_limit_cuts_the_rows_but_not_the_total() {
    let document = json_listing(&["--limit", "1"]);
    assert_eq!(document["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(document["total"], 2);
    let document = json_listing(&[]);
    let ids: Vec<_> = document["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["session_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "aaaaaaaa-0000-4000-8000-000000000001",
            "bbbbbbbb-0000-4000-8000-000000000002"
        ]
    );
    assert_eq!(document["total"], 2);
}

#[test]
fn json_row_carries_the_session_name() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("named.jsonl"), concat!(
        "{\"type\":\"session\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"cwd\":\"/project\"}\n",
        "{\"type\":\"message\",\"id\":\"u\",\"timestamp\":\"2026-01-01T00:00:01.000Z\",\"message\":{\"role\":\"user\",\"content\":\"Plan the garden.\"}}\n",
        "{\"type\":\"session_info\",\"id\":\"n\",\"parentId\":\"u\",\"timestamp\":\"2026-01-01T00:00:02.000Z\",\"name\":\"Garden plans\"}\n"
    )).unwrap();
    assert_eq!(
        json_listing_of(directory.path()),
        document(
            vec![json!({
                "session_id": "named",
                "last_activity": "2026-01-01T00:00:02.000Z",
                "last_entry_id": "n",
                "started": "2026-01-01T00:00:00.000Z",
                "cwd": "/project",
                "name": "Garden plans",
                "user_messages": 1,
                "assistant_messages": 0,
                "first_user_snippet": "Plan the garden."
            })],
            1,
            scope(1, json!({}))
        )
    );
}

#[test]
fn json_first_user_snippet_is_null_without_a_user_message() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("quiet.jsonl"), concat!(
        "{\"type\":\"session\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"cwd\":\"/project\"}\n",
        "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:01.000Z\",\"message\":{\"role\":\"assistant\",\"content\":\"Only me.\"}}\n"
    )).unwrap();
    let document = json_listing_of(directory.path());
    assert_eq!(document["sessions"][0]["first_user_snippet"], Value::Null);
    assert_eq!(document["sessions"][0]["user_messages"], 0);
}

#[test]
fn json_first_user_snippet_collapses_whitespace_and_cuts_at_160_characters() {
    let directory = tempfile::tempdir().unwrap();
    let message = format!("Plan the\n\n   garden {}", "x".repeat(200));
    let line = json!({
        "type": "message",
        "id": "u",
        "timestamp": "2026-01-01T00:00:01.000Z",
        "message": {"role": "user", "content": message}
    });
    std::fs::write(
        directory.path().join("long.jsonl"),
        format!(
            "{}\n{line}\n",
            r#"{"type":"session","timestamp":"2026-01-01T00:00:00.000Z","cwd":"/project"}"#
        ),
    )
    .unwrap();
    let expected = format!("Plan the garden {}…", "x".repeat(144));
    let document = json_listing_of(directory.path());
    assert_eq!(document["sessions"][0]["first_user_snippet"], expected);
}

#[test]
fn json_scope_object_states_project_session_since_until_and_exclusion() {
    let project = json_listing(&["--project", "/Users/me/proj-b"]);
    assert_eq!(
        project["scope"],
        scope(1, json!({"project": "/Users/me/proj-b"}))
    );
    let session = json_listing(&["--session", "aaaaaaaa-0000-4000-8000-000000000001"]);
    assert_eq!(
        session["scope"],
        scope(
            1,
            json!({"session": "aaaaaaaa-0000-4000-8000-000000000001"})
        )
    );
    let range = json_listing(&[
        "--since",
        "2026-01-02T09:00:00Z",
        "--until",
        "2026-01-02T09:01:05Z",
    ]);
    assert_eq!(range["scope"]["since"], "2026-01-02T09:00:00.000Z");
    assert_eq!(range["scope"]["until"], "2026-01-02T09:01:05.000Z");
    assert_eq!(range["scope"]["sessions"], 2);
}

#[test]
fn json_zero_sessions_is_an_empty_array_with_a_zero_total() {
    let empty_path = tempfile::tempdir().unwrap();
    assert_eq!(
        json_document(
            fixture_listing()
                .env("PATH", empty_path.path())
                .args(["--project", "/no-sessions"])
        ),
        document(vec![], 0, scope(0, json!({"project": "/no-sessions"})))
    );
}

#[test]
fn toon_zero_sessions_decodes_to_an_empty_array() {
    assert_eq!(
        toon_document(fixture_listing().args(["--project", "/no-sessions"])),
        document(vec![], 0, scope(0, json!({"project": "/no-sessions"})))
    );
}

#[test]
fn json_lists_claude_code_sessions_with_their_harness() {
    let document = json_document(command().args([
        "--harness",
        "claude-code",
        "--root",
        "fixtures/claude-code/projects",
        "sessions",
    ]));
    assert_eq!(document["scope"]["harness"], "claude-code");
    assert_eq!(document["scope"]["sessions"], 2);
    assert_eq!(document["total"], 2);
    let mut ids: Vec<_> = document["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["session_id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "11111111-0000-4000-8000-000000000001",
            "22222222-0000-4000-8000-000000000002"
        ]
    );
}

#[test]
fn decoded_toon_equals_the_json_document() {
    assert_eq!(toon_document(&mut fixture_listing()), json_listing(&[]));
}

#[test]
fn json_errors_stay_plain_text_on_stderr_without_stdout() {
    let stderr = assert_runtime_error(fixture_listing().args([
        "--format",
        "json",
        "--session",
        "missing-id",
    ]));
    assert!(serde_json::from_slice::<Value>(&stderr).is_err());
}

#[test]
fn project_lists_only_its_session_and_states_the_project() {
    assert_eq!(
        json_listing(&["--project", "/Users/me/proj-b"]),
        document(
            vec![row_b()],
            1,
            scope(1, json!({"project": "/Users/me/proj-b"}))
        )
    );
}

#[test]
fn since_filters_counts_and_first_text_but_keeps_the_selected_file_count() {
    let mut row = row_a();
    row["user_messages"] = json!(2);
    row["assistant_messages"] = json!(0);
    row["first_user_snippet"] = json!("Echo valley signal.");
    assert_eq!(
        json_listing(&["--since", "2026-01-02T09:01:00Z"]),
        document(
            vec![row],
            1,
            scope(2, json!({"since": "2026-01-02T09:01:00.000Z"}))
        )
    );
}

#[test]
fn session_option_lists_the_named_active_session() {
    let session = "bbbbbbbb-0000-4000-8000-000000000002";
    assert_eq!(
        json_document(
            fixture_listing()
                .env("PI_SESSION_ID", session)
                .args(["--session", session])
        ),
        document(vec![row_b()], 1, scope(1, json!({"session": session})))
    );
}

#[test]
fn until_changes_the_last_entry_and_activity() {
    let document = json_listing(&["--until", "2026-01-02T09:01:05Z"]);
    let mut row = row_a();
    row["last_activity"] = json!("2026-01-02T09:01:04.000Z");
    row["last_entry_id"] = json!("a14");
    row["user_messages"] = json!(4);
    assert_eq!(document["sessions"][0], row);
    assert_eq!(document["sessions"].as_array().unwrap().len(), 2);
    assert_eq!(document["total"], 2);
    assert_eq!(
        document["scope"],
        scope(2, json!({"until": "2026-01-02T09:01:05.000Z"}))
    );
}

#[test]
fn session_directory_lists_its_top_level_session_only() {
    assert_eq!(
        json_document(command().args([
            "--session-dir",
            "fixtures/sessions/--Users-me-proj-b--",
            "sessions",
        ])),
        document(vec![row_b()], 1, scope(1, json!({})))
    );
}

#[test]
fn active_session_is_left_out_by_default() {
    assert_eq!(
        json_document(
            fixture_listing().env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        ),
        document(vec![row_a()], 1, scope(1, json!({"active_excluded": true})))
    );
}

#[test]
fn include_active_keeps_the_active_session_without_an_exclusion_clause() {
    assert_eq!(
        json_document(
            fixture_listing()
                .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
                .arg("--include-active")
        ),
        json_listing(&[])
    );
}

#[test]
fn range_without_entries_keeps_the_full_file_count() {
    assert_eq!(
        json_listing(&["--since", "2026-01-03T00:00:00Z"]),
        document(
            vec![],
            0,
            scope(2, json!({"since": "2026-01-03T00:00:00.000Z"}))
        )
    );
}

#[test]
fn missing_root_exits_one_without_stdout() {
    let directory = tempfile::tempdir().unwrap();
    assert_runtime_error(
        command()
            .arg("--root")
            .arg(directory.path().join("missing"))
            .arg("sessions"),
    );
}

#[test]
fn missing_session_exits_one_without_stdout() {
    assert_runtime_error(fixture_listing().args(["--session", "missing-id"]));
}

#[test]
fn invalid_time_is_a_usage_error_without_stdout() {
    assert_usage_error(fixture_listing().args(["--since", "7d"]));
}

#[test]
fn listed_session_and_last_entry_open_the_end_with_show() {
    let listing = json_listing(&[]);
    let session_id = listing["sessions"][0]["session_id"].as_str().unwrap();
    let entry_id = listing["sessions"][0]["last_entry_id"].as_str().unwrap();
    let shown = json_document(command().args([
        "--root",
        "fixtures/sessions",
        "show",
        session_id,
        "--around",
        entry_id,
        "--before",
        "2",
        "--after",
        "0",
    ]));
    assert_eq!(shown["session_id"], session_id);
    assert_eq!(shown["anchor_id"], entry_id);
    let entry = |id: &str, timestamp: &str, text: &str| {
        json!({
            "id": id,
            "timestamp": timestamp,
            "boundary": null,
            "blocks": [{"kind": "user", "text": text}]
        })
    };
    assert_eq!(
        shown["entries"],
        json!([
            entry("a13", "2026-01-02T09:00:03.000Z", "Twin harbor signal."),
            entry("a14", "2026-01-02T09:01:04.000Z", "Echo valley signal."),
            entry("a15", "2026-01-02T09:01:05.000Z", "Echo valley signal."),
        ])
    );
    assert_eq!(shown["fork"], Value::Null);
}

#[test]
fn default_listing_prints_both_rows_newest_first_and_both_summary_lines() {
    assert_eq!(
        json_listing(&[]),
        document(vec![row_a(), row_b()], 2, scope(2, json!({})))
    );
}
