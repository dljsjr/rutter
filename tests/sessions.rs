use assert_cmd::Command;

#[test]
fn json_listing_prints_the_exact_versioned_document_for_the_newest_session() {
    command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "sessions",
            "--limit",
            "1",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(concat!(
            "{\n",
            "  \"schema_version\": 1,\n",
            "  \"sessions\": [\n",
            "    {\n",
            "      \"session_id\": \"aaaaaaaa-0000-4000-8000-000000000001\",\n",
            "      \"last_activity\": \"2026-01-02T09:01:05.000Z\",\n",
            "      \"last_entry_id\": \"a15\",\n",
            "      \"started\": \"2026-01-01T09:00:00.000Z\",\n",
            "      \"cwd\": \"/Users/me/proj/a\",\n",
            "      \"name\": null,\n",
            "      \"user_messages\": 5,\n",
            "      \"assistant_messages\": 3,\n",
            "      \"first_user_snippet\": \"Amber garden plans grow.\"\n",
            "    }\n",
            "  ],\n",
            "  \"total\": 2,\n",
            "  \"scope\": {\n",
            "    \"sessions\": 2,\n",
            "    \"harness\": \"pi\",\n",
            "    \"project\": null,\n",
            "    \"session\": null,\n",
            "    \"since\": null,\n",
            "    \"until\": null,\n",
            "    \"nested\": false,\n",
            "    \"active_excluded\": false\n",
            "  }\n",
            "}\n"
        ));
}

#[test]
fn toon_listing_prints_the_exact_versioned_table_for_the_newest_session() {
    command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "toon",
            "sessions",
            "--limit",
            "1",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(concat!(
            "schema_version: 1\n",
            "sessions[1]{session_id,last_activity,last_entry_id,started,cwd,name,user_messages,assistant_messages,first_user_snippet}:\n",
            "  aaaaaaaa-0000-4000-8000-000000000001,\"2026-01-02T09:01:05.000Z\",a15,\"2026-01-01T09:00:00.000Z\",/Users/me/proj/a,null,5,3,Amber garden plans grow.\n",
            "total: 2\n",
            "scope:\n",
            "  sessions: 2\n",
            "  harness: pi\n",
            "  project: null\n",
            "  session: null\n",
            "  since: null\n",
            "  until: null\n",
            "  nested: false\n",
            "  active_excluded: false\n"
        ));
}

fn json_listing(options: &[&str]) -> serde_json::Value {
    let output = command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "sessions",
        ])
        .args(options)
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    serde_json::from_slice(&output).unwrap()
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

fn json_listing_of(directory: &std::path::Path) -> serde_json::Value {
    let output = command()
        .arg("--session-dir")
        .arg(directory)
        .args(["--format", "json", "sessions"])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    serde_json::from_slice(&output).unwrap()
}

#[test]
fn json_row_carries_the_session_name() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("named.jsonl"), concat!(
        "{\"type\":\"session\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"cwd\":\"/project\"}\n",
        "{\"type\":\"message\",\"id\":\"u\",\"timestamp\":\"2026-01-01T00:00:01.000Z\",\"message\":{\"role\":\"user\",\"content\":\"Plan the garden.\"}}\n",
        "{\"type\":\"session_info\",\"id\":\"n\",\"parentId\":\"u\",\"timestamp\":\"2026-01-01T00:00:02.000Z\",\"name\":\"Garden plans\"}\n"
    )).unwrap();
    let document = json_listing_of(directory.path());
    assert_eq!(
        document["sessions"],
        serde_json::json!([{
            "session_id": "named",
            "last_activity": "2026-01-01T00:00:02.000Z",
            "last_entry_id": "n",
            "started": "2026-01-01T00:00:00.000Z",
            "cwd": "/project",
            "name": "Garden plans",
            "user_messages": 1,
            "assistant_messages": 0,
            "first_user_snippet": "Plan the garden."
        }])
    );
}

#[test]
fn json_first_user_snippet_is_null_where_the_text_prints_no_user_message() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("quiet.jsonl"), concat!(
        "{\"type\":\"session\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"cwd\":\"/project\"}\n",
        "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:01.000Z\",\"message\":{\"role\":\"assistant\",\"content\":\"Only me.\"}}\n"
    )).unwrap();
    let document = json_listing_of(directory.path());
    assert_eq!(
        document["sessions"][0]["first_user_snippet"],
        serde_json::Value::Null
    );
    assert_eq!(document["sessions"][0]["user_messages"], 0);
    command()
        .arg("--session-dir")
        .arg(directory.path())
        .arg("sessions")
        .assert()
        .success()
        .stdout(predicates::str::contains("    [No user message.]\n"));
}

#[test]
fn json_first_user_snippet_collapses_whitespace_and_cuts_at_160_characters() {
    let directory = tempfile::tempdir().unwrap();
    let message = format!("Plan the\n\n   garden {}", "x".repeat(200));
    let line = serde_json::json!({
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
    command()
        .arg("--session-dir")
        .arg(directory.path())
        .arg("sessions")
        .assert()
        .success()
        .stdout(predicates::str::contains(format!("    {expected}\n")));
}

#[test]
fn json_scope_object_states_project_session_since_until_and_exclusion() {
    let project = json_listing(&["--project", "/Users/me/proj-b"]);
    assert_eq!(
        project["scope"],
        serde_json::json!({
            "sessions": 1,
            "harness": "pi",
            "project": "/Users/me/proj-b",
            "session": null,
            "since": null,
            "until": null,
            "nested": false,
            "active_excluded": false
        })
    );
    let session = json_listing(&["--session", "aaaaaaaa-0000-4000-8000-000000000001"]);
    assert_eq!(
        session["scope"],
        serde_json::json!({
            "sessions": 1,
            "harness": "pi",
            "project": null,
            "session": "aaaaaaaa-0000-4000-8000-000000000001",
            "since": null,
            "until": null,
            "nested": false,
            "active_excluded": false
        })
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
fn json_scope_marks_the_excluded_active_session() {
    let output = command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "sessions",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(document["scope"]["active_excluded"], true);
    assert_eq!(document["total"], 1);
}

#[test]
fn json_zero_sessions_is_an_empty_array_with_a_zero_total() {
    let document = json_listing(&["--project", "/no-sessions"]);
    assert_eq!(
        document,
        serde_json::json!({
            "schema_version": 1,
            "sessions": [],
            "total": 0,
            "scope": {
                "sessions": 0,
                "harness": "pi",
                "project": "/no-sessions",
                "session": null,
                "since": null,
                "until": null,
                "nested": false,
                "active_excluded": false
            }
        })
    );
}

#[test]
fn toon_zero_sessions_is_an_empty_inline_array() {
    command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "toon",
            "sessions",
            "--project",
            "/no-sessions",
        ])
        .assert()
        .success()
        .stdout(predicates::str::starts_with(
            "schema_version: 1\nsessions: []\ntotal: 0\nscope:\n",
        ));
}

#[test]
fn json_session_directory_lists_its_top_level_session() {
    let output = command()
        .args([
            "--session-dir",
            "fixtures/sessions/--Users-me-proj-b--",
            "--format",
            "json",
            "sessions",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(document["total"], 1);
    assert_eq!(
        document["sessions"][0]["session_id"],
        "bbbbbbbb-0000-4000-8000-000000000002"
    );
    assert_eq!(
        document["sessions"][0]["first_user_snippet"],
        "Shared ORCHARD meadow."
    );
    assert_eq!(document["scope"]["sessions"], 1);
}

#[test]
fn json_lists_claude_code_sessions_with_their_harness() {
    let output = command()
        .args([
            "--harness",
            "claude-code",
            "--root",
            "fixtures/claude-code/projects",
            "--format",
            "json",
            "sessions",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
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
    let run = |format: &str| {
        command()
            .args([
                "--root",
                "fixtures/sessions",
                "--format",
                format,
                "sessions",
            ])
            .assert()
            .success()
            .stderr("")
            .get_output()
            .stdout
            .clone()
    };
    let json: serde_json::Value = serde_json::from_slice(&run("json")).unwrap();
    let toon: serde_json::Value =
        toon_format::decode_default(std::str::from_utf8(&run("toon")).unwrap()).unwrap();
    assert_eq!(toon, json);
}

#[test]
fn json_errors_stay_plain_text_on_stderr_without_stdout() {
    command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "sessions",
            "--session",
            "missing-id",
        ])
        .assert()
        .code(1)
        .stdout("")
        .stderr("session missing-id not found\n");
}

const ROW_A: &str = "1. 2026-01-02T09:01:05.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a15\n    started 2026-01-01T09:00:00.000Z  cwd /Users/me/proj/a  user 5  assistant 3\n    Amber garden plans grow.\n\n";
const ROW_B: &str = "1. 2026-01-02T09:00:13.000Z  session bbbbbbbb-0000-4000-8000-000000000002  last entry b13\n    started 2026-01-02T09:00:00.000Z  cwd /Users/me/proj/b  user 3  assistant 5\n    Shared ORCHARD meadow.\n\n";

fn command() -> Command {
    let mut command = crate::clean_command();
    command
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE");
    command
}

fn sessions(options: &[&str]) -> String {
    let output = command()
        .args(["--root", "fixtures/sessions", "sessions"])
        .args(options)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn project_lists_only_its_session_and_states_the_project() {
    assert_eq!(
        sessions(&["--project", "/Users/me/proj-b"]),
        format!(
            "{ROW_B}1 session with entries.\nScope: 1 session; harness pi; project /Users/me/proj-b.\n"
        )
    );
}

#[test]
fn since_filters_counts_and_first_text_but_keeps_the_selected_file_count() {
    assert_eq!(
        sessions(&["--since", "2026-01-02T09:01:00Z"]),
        "1. 2026-01-02T09:01:05.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a15\n    started 2026-01-01T09:00:00.000Z  cwd /Users/me/proj/a  user 2  assistant 0\n    Echo valley signal.\n\n1 session with entries.\nScope: 2 sessions; harness pi; since 2026-01-02T09:01:00.000Z.\n"
    );
}

#[test]
fn session_option_lists_the_named_active_session() {
    command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        .args(["--root", "fixtures/sessions", "sessions", "--session", "bbbbbbbb-0000-4000-8000-000000000002"])
        .assert().success()
        .stdout(format!("{ROW_B}1 session with entries.\nScope: 1 session; harness pi; session bbbbbbbb-0000-4000-8000-000000000002.\n"));
}

#[test]
fn until_changes_the_last_entry_and_activity() {
    let output = sessions(&["--until", "2026-01-02T09:01:05Z"]);
    assert!(output.starts_with("1. 2026-01-02T09:01:04.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a14\n"));
    assert!(output.contains("user 4  assistant 3\n"));
    assert!(!output.contains("last entry a15"));
    assert!(output.ends_with(
        "2 sessions with entries.\nScope: 2 sessions; harness pi; until 2026-01-02T09:01:05.000Z.\n"
    ));
}

#[test]
fn session_directory_lists_its_top_level_session_only() {
    command()
        .args([
            "--session-dir",
            "fixtures/sessions/--Users-me-proj-b--",
            "sessions",
        ])
        .assert()
        .success()
        .stdout(format!(
            "{ROW_B}1 session with entries.\nScope: 1 session; harness pi.\n"
        ));
}

#[test]
fn active_session_is_left_out_by_default() {
    command()
        .env(
            "PI_SESSION_ID",
            "bbbbbbbb-0000-4000-8000-000000000002",
        )
        .args(["--root", "fixtures/sessions", "sessions"])
        .assert()
        .success()
        .stdout(format!(
            "{ROW_A}1 session with entries.\nScope: 1 session; harness pi; active session excluded.\n"
        ));
}

#[test]
fn include_active_keeps_the_active_session_without_an_exclusion_clause() {
    command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        .args([
            "--root",
            "fixtures/sessions",
            "sessions",
            "--include-active",
        ])
        .assert()
        .success()
        .stdout(sessions(&[]));
}

#[test]
fn project_without_sessions_succeeds_without_duckdb() {
    let empty_path = tempfile::tempdir().unwrap();
    command()
        .env("PATH", empty_path.path())
        .args([
            "--root",
            "fixtures/sessions",
            "sessions",
            "--project",
            "/no-sessions",
        ])
        .assert()
        .success()
        .stdout("No sessions with entries.\nScope: 0 sessions; harness pi; project /no-sessions.\n")
        .stderr("");
}

#[test]
fn range_without_entries_keeps_the_full_file_count() {
    assert_eq!(
        sessions(&["--since", "2026-01-03T00:00:00Z"]),
        "No sessions with entries.\nScope: 2 sessions; harness pi; since 2026-01-03T00:00:00.000Z.\n"
    );
}

#[test]
fn missing_root_exits_one_and_names_the_source_without_stdout() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing");
    command()
        .arg("--root")
        .arg(&missing)
        .arg("sessions")
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!("no session files under {}\n", missing.display()));
}

#[test]
fn missing_session_exits_one_without_stdout() {
    command()
        .args([
            "--root",
            "fixtures/sessions",
            "sessions",
            "--session",
            "missing-id",
        ])
        .assert()
        .code(1)
        .stdout("")
        .stderr("session missing-id not found\n");
}

#[test]
fn invalid_time_is_a_usage_error_without_stdout() {
    command()
        .args(["--root", "fixtures/sessions", "sessions", "--since", "7d"])
        .assert()
        .code(2)
        .stdout("")
        .stderr("invalid --since value '7d'; use YYYY-MM-DD or an RFC 3339 timestamp\n");
}

#[test]
fn named_session_prints_its_name_line() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("named.jsonl"), concat!(
        "{\"type\":\"session\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"cwd\":\"/project\"}\n",
        "{\"type\":\"message\",\"id\":\"u\",\"timestamp\":\"2026-01-01T00:00:01.000Z\",\"message\":{\"role\":\"user\",\"content\":\"Plan the garden.\"}}\n",
        "{\"type\":\"session_info\",\"id\":\"n\",\"parentId\":\"u\",\"timestamp\":\"2026-01-01T00:00:02.000Z\",\"name\":\"Garden plans\"}\n"
    )).unwrap();
    command().arg("--session-dir").arg(directory.path()).arg("sessions")
        .assert().success().stdout("1. 2026-01-01T00:00:02.000Z  session named  last entry n\n    started 2026-01-01T00:00:00.000Z  cwd /project  user 1  assistant 0\n    name: Garden plans\n    Plan the garden.\n\n1 session with entries.\nScope: 1 session; harness pi.\n");
}

#[test]
fn listed_session_and_last_entry_open_the_end_with_show() {
    let listing = sessions(&[]);
    let fields: Vec<_> = listing.lines().next().unwrap().split_whitespace().collect();
    let session_id = fields[3];
    let entry_id = fields[6];
    command()
        .args([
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
        ])
        .assert()
        .success()
        .stdout(format!(
            concat!(
                "Session {} around entry {}\n",
                "  2026-01-02T09:00:03.000Z  entry a13\n    user\n    Twin harbor signal.\n\n",
                "  2026-01-02T09:01:04.000Z  entry a14\n    user\n    Echo valley signal.\n\n",
                "> 2026-01-02T09:01:05.000Z  entry a15\n    user\n    Echo valley signal.\n\n"
            ),
            session_id, entry_id
        ));
}

#[test]
fn default_listing_prints_both_rows_newest_first_and_both_summary_lines() {
    assert_eq!(
        sessions(&[]),
        format!(
            "{ROW_A}{}2 sessions with entries.\nScope: 2 sessions; harness pi.\n",
            ROW_B.replacen("1.", "2.", 1)
        )
    );
}

#[test]
fn limit_keeps_the_newest_row_and_reports_the_total_before_the_cut() {
    assert_eq!(
        sessions(&["--limit", "1"]),
        format!("{ROW_A}Showing 1 of 2 sessions with entries.\nScope: 2 sessions; harness pi.\n")
    );
}

fn clean_command() -> Command {
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("rutter"));
    for variable in [
        "AI_AGENT",
        "PI_CODING_AGENT_DIR",
        "PI_CODING_AGENT_SESSION_DIR",
        "PI_SESSION_ID",
        "SANDPIPER_SESSION_ID",
        "PI_SESSION_FILE",
        "SANDPIPER_SESSION_FILE",
        "CLAUDE_CODE_SESSION_ID",
    ] {
        command.env_remove(variable);
    }
    command
}
