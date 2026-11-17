use assert_cmd::Command;

const ROOT: &str = "fixtures/claude-code/projects";
const SESSION_A: &str = "11111111-0000-4000-8000-000000000001";
const SESSION_B: &str = "22222222-0000-4000-8000-000000000002";

fn command() -> Command {
    let mut command = crate::clean_command();
    command
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args(["--harness", "claude-code", "--root", ROOT]);
    command
}

fn run(args: &[&str]) -> String {
    let output = command()
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn hits(output: &str) -> Vec<&str> {
    output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect()
}

#[test]
fn default_search_finds_four_harbor_hits_and_counts_the_unsearched_kinds() {
    let output = run(&["search", "--keyword", "harbor"]);
    assert_eq!(hits(&output).len(), 4, "{output}");
    assert!(output.ends_with("4 matches in user, assistant.\nNot searched: thinking 2, tool_call 1, tool_result 2, custom_message 1.\nScope: 2 sessions; harness claude-code.\n"), "{output}");
}

#[test]
fn include_all_finds_ten_harbor_hits_and_has_no_unsearched_line() {
    let output = run(&["search", "--keyword", "harbor", "--kinds", "all"]);
    assert_eq!(hits(&output).len(), 10, "{output}");
    assert!(output.ends_with("10 matches in user, assistant, thinking, tool_call, tool_result, custom_message.\nScope: 2 sessions; harness claude-code.\n"), "{output}");
}

#[test]
fn default_search_for_garden_finds_seven_hits() {
    let output = run(&["search", "--keyword", "garden"]);
    assert_eq!(hits(&output).len(), 7, "{output}");
    assert!(output.ends_with("7 matches in user, assistant.\nNot searched: thinking 1, tool_call 2, tool_result 2, custom_message 1.\nScope: 2 sessions; harness claude-code.\n"), "{output}");
}

#[test]
fn one_included_kind_replaces_the_default_kinds() {
    let output = run(&["search", "--keyword", "harbor", "--kinds", "tool_result"]);
    assert_eq!(hits(&output).len(), 2, "{output}");
    assert!(
        hits(&output)
            .iter()
            .all(|line| line.contains("  tool_result  "))
    );
    assert!(output.ends_with("2 matches in tool_result.\nNot searched: user 3, assistant 1, thinking 2, tool_call 1, custom_message 1.\nScope: 2 sessions; harness claude-code.\n"), "{output}");
}

#[test]
fn hit_line_shows_the_claude_code_session_id_and_entry_id() {
    let output = run(&["search", "--keyword", "lantern"]);
    let lines = hits(&output);
    assert_eq!(lines.len(), 1, "{output}");
    assert!(
        lines[0].contains(&format!("  assistant  session {SESSION_A}  entry a02  ")),
        "{output}"
    );
    assert!(
        output.contains("\n    Bright garden lantern.\n"),
        "{output}"
    );
}

#[test]
fn a_search_hit_on_a_later_result_names_the_entry_that_show_accepts() {
    let output = run(&["search", "--keyword", "grep", "--kinds", "tool_result"]);
    let lines = hits(&output);
    assert_eq!(lines.len(), 1, "{output}");
    assert!(
        lines[0].contains(&format!("session {SESSION_A}  entry a07  ")),
        "{output}"
    );
    let shown = run(&[
        "show", SESSION_A, "--around", "a07", "--before", "0", "--after", "0",
    ]);
    for text in [
        "Harbor map result.",
        "Garden grep result.",
        "Second garden line.",
    ] {
        assert!(shown.contains(text), "{shown}");
    }
}

#[test]
fn text_that_is_not_conversation_is_never_found() {
    for marker in [
        "markerblob",
        "markersubagent",
        "markersummary",
        "markersystem",
        "markersystemtwo",
        "markerattachment",
        "markerqueuedlist",
    ] {
        assert_eq!(
            run(&["search", "--keyword", marker, "--kinds", "all"]),
            "No matches in user, assistant, thinking, tool_call, tool_result, custom_message.\nScope: 2 sessions; harness claude-code.\n",
            "{marker}"
        );
        assert_eq!(
            run(&["search", "--keyword", marker]),
            "No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness claude-code.\n",
            "{marker}"
        );
    }
}

#[test]
fn queued_commands_that_are_not_user_prompts_are_custom_messages() {
    for (marker, entry) in [("markerqueuedother", "a13"), ("markerqueuedmeta", "a14")] {
        let output = run(&["search", "--keyword", marker, "--kinds", "custom_message"]);
        assert_eq!(hits(&output).len(), 1, "{output}");
        assert!(
            output.contains(&format!(
                "  custom_message  session {SESSION_A}  entry {entry}  "
            )),
            "{output}"
        );
    }
}

#[test]
fn project_a_selects_the_folder_with_every_non_alphanumeric_character_dashed() {
    let output = run(&[
        "search",
        "--keyword",
        "harbor",
        "--project",
        "/Users/me/proj-a",
    ]);
    assert_eq!(hits(&output).len(), 3, "{output}");
    assert!(output.ends_with("3 matches in user, assistant.\nNot searched: thinking 2, tool_call 1, tool_result 1, custom_message 1.\nScope: 1 session; harness claude-code; project /Users/me/proj-a.\n"), "{output}");
}

#[test]
fn project_b_selects_the_other_folder() {
    let output = run(&[
        "search",
        "--keyword",
        "harbor",
        "--project",
        "/Users/me/proj-b",
    ]);
    assert_eq!(hits(&output).len(), 1, "{output}");
    assert!(
        output.contains(&format!("session {SESSION_B}  entry b01  ")),
        "{output}"
    );
    assert!(output.ends_with("1 match in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 1, custom_message 0.\nScope: 1 session; harness claude-code; project /Users/me/proj-b.\n"), "{output}");
}

fn bare() -> Command {
    let mut command = crate::clean_command();
    command
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args(["--harness", "claude-code"]);
    command
}

fn stdout(mut command: Command) -> String {
    let output = command.assert().success().get_output().stdout.clone();
    String::from_utf8(output).unwrap()
}

const HARBOR_B_ONLY: &str = "1 match in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 1, custom_message 0.\n";

#[test]
fn session_option_searches_only_that_session() {
    let output = run(&["search", "--keyword", "harbor", "--session", SESSION_B]);
    assert_eq!(hits(&output).len(), 1, "{output}");
    assert!(
        output.ends_with(&format!(
            "{HARBOR_B_ONLY}Scope: 1 session; harness claude-code; session {SESSION_B}.\n"
        )),
        "{output}"
    );
}

#[test]
fn since_leaves_out_the_earlier_blocks_but_keeps_the_selected_files() {
    let output = run(&[
        "search",
        "--keyword",
        "harbor",
        "--since",
        "2026-01-02T00:00:00Z",
    ]);
    assert!(
        output.ends_with(&format!(
            "{HARBOR_B_ONLY}Scope: 2 sessions; harness claude-code; since 2026-01-02T00:00:00.000Z.\n"
        )),
        "{output}"
    );
}

#[test]
fn until_leaves_out_the_later_blocks() {
    let output = run(&[
        "search",
        "--keyword",
        "harbor",
        "--until",
        "2026-01-01T09:00:10Z",
    ]);
    assert_eq!(hits(&output).len(), 1, "{output}");
    assert!(
        output.contains(&format!("session {SESSION_A}  entry a01  ")),
        "{output}"
    );
    assert!(output.ends_with("1 match in user, assistant.\nNot searched: thinking 2, tool_call 1, tool_result 1, custom_message 0.\nScope: 2 sessions; harness claude-code; until 2026-01-01T09:00:10.000Z.\n"), "{output}");
}

#[test]
fn session_dir_searches_one_project_folder_without_its_subagent_transcripts() {
    let mut command = bare();
    command.args([
        "--session-dir",
        "fixtures/claude-code/projects/-Users-me-proj-a",
        "search",
        "--keyword",
        "harbor",
    ]);
    let output = stdout(command);
    assert_eq!(hits(&output).len(), 3, "{output}");
    assert!(output.ends_with("3 matches in user, assistant.\nNot searched: thinking 2, tool_call 1, tool_result 1, custom_message 1.\nScope: 1 session; harness claude-code.\n"), "{output}");
}

#[test]
fn the_active_claude_code_session_is_left_out_and_reported() {
    let mut command = command();
    command
        .env("CLAUDE_CODE_SESSION_ID", SESSION_A)
        .args(["search", "--keyword", "harbor"]);
    let output = stdout(command);
    assert!(
        output.ends_with(&format!(
            "{HARBOR_B_ONLY}Scope: 1 session; harness claude-code; active session excluded.\n"
        )),
        "{output}"
    );
}

#[test]
fn the_sandpiper_variable_does_not_name_the_active_session_under_claude_code() {
    let mut command = command();
    command
        .env("PI_SESSION_ID", SESSION_A)
        .args(["search", "--keyword", "harbor"]);
    let output = stdout(command);
    assert_eq!(hits(&output).len(), 4, "{output}");
    assert!(
        output.ends_with("Scope: 2 sessions; harness claude-code.\n"),
        "{output}"
    );
}

#[test]
fn include_active_keeps_the_active_session() {
    let mut command = command();
    command.env("CLAUDE_CODE_SESSION_ID", SESSION_A).args([
        "search",
        "--keyword",
        "harbor",
        "--include-active",
    ]);
    let output = stdout(command);
    assert_eq!(hits(&output).len(), 4, "{output}");
    assert!(
        output.ends_with("Scope: 2 sessions; harness claude-code.\n"),
        "{output}"
    );
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn without_root_the_claude_code_store_under_home_is_read() {
    let home = tempfile::tempdir().unwrap();
    copy_dir(
        std::path::Path::new(ROOT),
        &home.path().join(".claude/projects"),
    );
    let mut command = bare();
    command
        .env("HOME", home.path())
        .args(["search", "--keyword", "harbor"]);
    let output = stdout(command);
    assert_eq!(hits(&output).len(), 4, "{output}");
    assert!(
        output.ends_with("Scope: 2 sessions; harness claude-code.\n"),
        "{output}"
    );
}

fn sessions_text() -> String {
    format!(
        concat!(
            "1. 2026-01-02T09:00:09.000Z  session {b}  last entry b09\n",
            "    started 2026-01-02T09:00:01.000Z  cwd /Users/me/proj-b  user 2  assistant 3\n",
            "    name: Garden survey\n",
            "    Harbor survey begins.\n\n",
            "2. 2026-01-01T09:00:20.000Z  session {a}  last entry a20\n",
            "    started 2026-01-01T09:00:01.000Z  cwd /Users/me/proj-a  user 4  assistant 4\n",
            "    name: Harbor planning\n",
            "    Plan the harbor garden.\n\n",
            "2 sessions with entries.\n",
            "Scope: 2 sessions; harness claude-code.\n"
        ),
        a = SESSION_A,
        b = SESSION_B
    )
}

#[test]
fn sessions_prints_both_sessions_newest_first_with_names_counts_and_last_entries() {
    assert_eq!(run(&["sessions"]), sessions_text());
}

#[test]
fn show_prints_a_window_around_an_entry_with_blocks_of_several_kinds() {
    assert_eq!(
        run(&[
            "show", SESSION_A, "--around", "a09", "--before", "1", "--after", "1"
        ]),
        format!(
            concat!(
                "Session {a} around entry a09\n",
                "  2026-01-01T09:00:07.000Z  entry a07\n",
                "    tool_result\n",
                "    Harbor map result.\n",
                "    tool_result\n",
                "    Garden grep result.\n",
                "    tool_result\n",
                "    Second garden line.\n\n",
                "> 2026-01-01T09:00:09.000Z  entry a09\n",
                "    thinking\n",
                "    Quiet harbor thought.\n",
                "    assistant\n",
                "    Garden answer.\n",
                "    tool_call\n",
                "    Bash {{\"command\":\"ls\"}}\n\n",
                "  2026-01-01T09:00:10.000Z  entry a10\n",
                "    custom_message\n",
                "    Harbor meta note.\n\n",
            ),
            a = SESSION_A
        )
    );
}

#[test]
fn show_walks_towards_the_start_across_the_compaction() {
    assert_eq!(
        run(&[
            "show", SESSION_A, "--around", "a19", "--before", "2", "--after", "0"
        ]),
        format!(
            concat!(
                "Session {a} around entry a19\n",
                "  2026-01-01T09:00:13.000Z  entry a13\n",
                "    custom_message\n",
                "    markerqueuedother\n\n",
                "  2026-01-01T09:00:14.000Z  entry a14\n",
                "    custom_message\n",
                "    markerqueuedmeta\n\n",
                "> 2026-01-01T09:00:19.000Z  entry a19\n",
                "    user\n",
                "    Garden after compaction.\n\n",
            ),
            a = SESSION_A
        )
    );
}

#[test]
fn show_walks_through_parallel_calls_and_all_results_in_both_directions() {
    for (anchor, before, after) in [("a03", "0", "2"), ("a09", "2", "0")] {
        let output = run(&[
            "show", SESSION_A, "--around", anchor, "--before", before, "--after", after,
        ]);
        assert!(!output.contains("Stopped at fork"), "{output}");
        for text in [
            "entry a03",
            "entry a07",
            "entry a09",
            "Read {\"path\":\"harbor map\"}",
            "Grep {\"pattern\":\"garden\"}",
            "Harbor map result.",
            "Garden grep result.",
            "Second garden line.",
        ] {
            assert!(output.contains(text), "{text}: {output}");
        }
        assert_eq!(output.matches("    tool_result\n").count(), 3, "{output}");
    }
}

#[test]
fn show_still_stops_at_a_real_fork_with_both_continuation_ids() {
    let directory = tempfile::tempdir().unwrap();
    let lines = [
        r#"{"type":"assistant","uuid":"reply","parentUuid":null,"timestamp":"2026-01-03T09:00:01.000Z","cwd":"/w","message":{"id":"m","content":[{"type":"text","text":"answer"}]}}"#,
        r#"{"type":"user","uuid":"left","parentUuid":"reply","timestamp":"2026-01-03T09:00:02.000Z","cwd":"/w","message":{"content":"first prompt"}}"#,
        r#"{"type":"user","uuid":"right","parentUuid":"reply","timestamp":"2026-01-03T09:00:03.000Z","cwd":"/w","message":{"content":"edited prompt"}}"#,
    ];
    std::fs::write(directory.path().join("fork.jsonl"), lines.join("\n")).unwrap();
    let mut command = bare();
    command.arg("--session-dir").arg(directory.path()).args([
        "show", "fork", "--around", "reply", "--before", "0", "--after", "5",
    ]);
    let output = stdout(command);
    assert!(
        output.ends_with("Stopped at fork reply. Continuations: left, right.\n"),
        "{output}"
    );
    assert!(!output.contains("first prompt"), "{output}");
    assert!(!output.contains("edited prompt"), "{output}");
}

#[test]
fn show_anchors_on_an_entry_without_conversation_text() {
    assert_eq!(
        run(&[
            "show", SESSION_A, "--around", "a15", "--before", "1", "--after", "1"
        ]),
        format!(
            concat!(
                "Session {a} around entry a15\n",
                "  2026-01-01T09:00:14.000Z  entry a14\n",
                "    custom_message\n",
                "    markerqueuedmeta\n\n",
                "> 2026-01-01T09:00:15.000Z  entry a15\n",
                "    [No conversation text.]\n\n",
                "  2026-01-01T09:00:19.000Z  entry a19\n",
                "    user\n",
                "    Garden after compaction.\n\n",
            ),
            a = SESSION_A
        )
    );
}

#[test]
fn a_sessions_row_gives_the_ids_that_open_the_end_of_the_session() {
    let listing = run(&["sessions", "--project", "/Users/me/proj-a"]);
    let row = listing.lines().next().unwrap();
    let mut words = row.split("  ");
    let session = words
        .find_map(|word| word.strip_prefix("session "))
        .unwrap();
    let entry = row.rsplit("last entry ").next().unwrap();
    assert_eq!((session, entry), (SESSION_A, "a20"));
    assert_eq!(
        run(&[
            "show", session, "--around", entry, "--before", "1", "--after", "1"
        ]),
        format!(
            concat!(
                "Session {a} around entry a20\n",
                "  2026-01-01T09:00:19.000Z  entry a19\n",
                "    user\n",
                "    Garden after compaction.\n\n",
                "> 2026-01-01T09:00:20.000Z  entry a20\n",
                "    assistant\n",
                "    Harbor wrap-up.\n\n",
            ),
            a = SESSION_A
        )
    );
}

#[test]
fn the_pi_harness_finds_nothing_in_claude_code_files() {
    let mut command = crate::clean_command();
    command
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args([
            "--harness",
            "pi",
            "--root",
            ROOT,
            "search",
            "--keyword",
            "harbor",
        ]);
    assert_eq!(
        stdout(command),
        "No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"
    );
}

#[test]
fn the_pi_harness_still_finds_three_harbor_matches_in_the_pi_fixtures() {
    let mut command = crate::clean_command();
    command
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
        ]);
    let output = stdout(command);
    assert_eq!(hits(&output).len(), 3, "{output}");
    assert!(
        output.ends_with("Scope: 2 sessions; harness pi.\n"),
        "{output}"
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

fn linked_session_file() -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), format!(r#"{{"type":"custom","customType":"pccp/cc-session","data":{{"ccSessionId":"{SESSION_A}"}}}}"#)).unwrap();
    file
}

#[test]
fn active_pi_copy_is_excluded_from_claude_code_search() {
    let file = linked_session_file();
    let mut command = command();
    command
        .env("PI_SESSION_FILE", file.path())
        .args(["search", "--keyword", "harbor"]);
    let output = stdout(command);
    assert!(
        output.ends_with("Scope: 1 session; harness claude-code; active session excluded.\n"),
        "{output}"
    );
    assert_eq!(hits(&output).len(), 1);
}

#[test]
fn unreadable_active_file_reports_a_runtime_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing");
    let reason = std::fs::File::open(&path).unwrap_err();
    command()
        .env("PI_SESSION_FILE", &path)
        .args(["search", "--keyword", "harbor"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "cannot read the active session file {}: {reason}\n",
            path.display()
        ));
}

#[test]
fn include_active_does_not_read_the_active_file() {
    let directory = tempfile::tempdir().unwrap();
    command()
        .env("PI_SESSION_FILE", directory.path().join("missing"))
        .args(["search", "--keyword", "harbor", "--include-active"])
        .assert()
        .success()
        .stdout(predicates::str::ends_with(
            "Scope: 2 sessions; harness claude-code.\n",
        ));
}

#[test]
fn explicit_session_does_not_read_the_active_file() {
    let directory = tempfile::tempdir().unwrap();
    command()
        .env("PI_SESSION_FILE", directory.path().join("missing"))
        .args(["search", "--keyword", "harbor", "--session", SESSION_A])
        .assert()
        .success()
        .stdout(predicates::str::ends_with(format!(
            "Scope: 1 session; harness claude-code; session {SESSION_A}.\n"
        )));
}

#[test]
fn active_pi_copy_is_kept_when_requested() {
    let file = linked_session_file();
    for options in [vec!["--include-active"], vec!["--session", SESSION_A]] {
        let mut command = command();
        command
            .env("PI_SESSION_FILE", file.path())
            .args(["search", "--keyword", "harbor"])
            .args(&options);
        let output = stdout(command);
        assert_eq!(hits(&output).len(), if options.len() == 1 { 4 } else { 3 });
        assert!(!output.contains("active session excluded"));
    }
}

#[test]
fn linked_and_direct_active_ids_are_combined() {
    let file = linked_session_file();
    command()
        .env("PI_SESSION_FILE", file.path())
        .env("CLAUDE_CODE_SESSION_ID", SESSION_B)
        .args(["search", "--keyword", "harbor"])
        .assert()
        .success()
        .stdout(predicates::str::ends_with(
            "Scope: 0 sessions; harness claude-code; active session excluded.\n",
        ));
}

#[test]
fn pi_ignores_the_active_session_file() {
    let file = linked_session_file();
    for path in [
        file.path().to_path_buf(),
        file.path().with_extension("missing"),
    ] {
        clean_command()
            .env("PI_SESSION_FILE", path)
            .args([
                "--harness",
                "pi",
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                "harbor",
            ])
            .assert()
            .success()
            .stdout(predicates::str::ends_with(
                "Scope: 2 sessions; harness pi.\n",
            ));
    }
}

#[test]
fn sessions_applies_the_linked_active_session_rules() {
    let file = linked_session_file();
    let missing = file.path().with_extension("missing");
    command()
        .env("PI_SESSION_FILE", file.path())
        .arg("sessions")
        .assert()
        .success()
        .stdout(predicates::str::ends_with(
            "Scope: 1 session; harness claude-code; active session excluded.\n",
        ));
    command().env("PI_SESSION_FILE", file.path()).env("CLAUDE_CODE_SESSION_ID", SESSION_B).arg("sessions").assert().success().stdout("No sessions with entries.\nScope: 0 sessions; harness claude-code; active session excluded.\n");
    for path in [file.path(), missing.as_path()] {
        command()
            .env("PI_SESSION_FILE", path)
            .args(["sessions", "--include-active"])
            .assert()
            .success()
            .stdout(sessions_text());
        command()
            .env("PI_SESSION_FILE", path)
            .args(["sessions", "--session", SESSION_A])
            .assert()
            .success()
            .stdout(predicates::str::ends_with(format!(
                "Scope: 1 session; harness claude-code; session {SESSION_A}.\n"
            )));
    }
    let reason = std::fs::File::open(&missing).unwrap_err();
    command()
        .env("PI_SESSION_FILE", &missing)
        .arg("sessions")
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "cannot read the active session file {}: {reason}\n",
            missing.display()
        ));
}

#[test]
fn an_empty_active_file_variable_names_no_file() {
    command()
        .env("PI_SESSION_FILE", "")
        .args(["search", "--keyword", "harbor"])
        .assert()
        .success()
        .stdout(predicates::str::ends_with(
            "Scope: 2 sessions; harness claude-code.\n",
        ));
}
