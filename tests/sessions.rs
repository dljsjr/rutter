use assert_cmd::Command;

const ROW_A: &str = "1. 2026-01-02T09:01:05.000Z  session aaaaaaaa-0000-4000-8000-000000000001  last entry a15\n    started 2026-01-01T09:00:00.000Z  cwd /Users/me/proj/a  user 5  assistant 3\n    Amber garden plans grow.\n\n";
const ROW_B: &str = "1. 2026-01-02T09:00:13.000Z  session bbbbbbbb-0000-4000-8000-000000000002  last entry b13\n    started 2026-01-02T09:00:00.000Z  cwd /Users/me/proj/b  user 3  assistant 5\n    Shared ORCHARD meadow.\n\n";

fn command() -> Command {
    let mut command = crate::clean_command();
    command.env_remove("SANDPIPER_SESSION_ID");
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
        .env("SANDPIPER_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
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
            "SANDPIPER_SESSION_ID",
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
        .env(
            "SANDPIPER_SESSION_ID",
            "bbbbbbbb-0000-4000-8000-000000000002",
        )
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
        "SANDPIPER_SESSION_ID",
        "SANDPIPER_SESSION_FILE",
        "CLAUDE_CODE_SESSION_ID",
    ] {
        command.env_remove(variable);
    }
    command
}
