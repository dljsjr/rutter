use assert_cmd::Command;

mod common;

use common::scrubbed_command;

const HOME: &str = "fixtures/codex";
const ROOT: &str = "01a1aa6c-5a40-7000-8000-000000000001";
const WALL: &str = "01a1aa6c-6a18-7000-8000-000000000002";
const GATE: &str = "01a1aa6c-6a20-7000-8000-000000000003";
const ORIGINAL: &str = "01a1afa0-1b80-7000-8000-000000000004";
const REWIND: &str = "01a1afa0-1b80-7000-8000-000000000004_01a1afa4-b0e0-7000-8000-0000000000f4";
const FORK: &str = "01a1afa5-9c40-7000-8000-000000000005";
const ARCHIVED: &str = "01a18c48-3c80-7000-8000-000000000006";
const COMPRESSED: &str = "01a14eb1-0000-7000-8000-000000000007";
const PAIR: &str = "01a15e4a-ca80-7000-8000-000000000008";
const BOTH: &str = "01a16d1b-d880-7000-8000-000000000009";
const CODE_MODE: &str = "01a20e12-2580-7000-8000-000000000012";
const DIRECT: &str = "01a20e2d-9cc0-7000-8000-000000000013";
const COMPACTED: &str = "01a2136f-7000-7000-8000-000000000014";
const FAILED: &str = "01a213a6-5e80-7000-8000-000000000015";
const LEGACY: &str = "01a21827-ef00-7000-8000-000000000016";
const LEGACY_FAILED: &str = "01a21831-16c0-7000-8000-000000000017";
const IMPORTED: &str = "01a21d85-3980-7000-8000-000000000018";
/// The sessions of the reader cases, which every listing of the whole home holds.
const READER: [&str; 7] = [
    CODE_MODE,
    DIRECT,
    COMPACTED,
    FAILED,
    LEGACY,
    LEGACY_FAILED,
    IMPORTED,
];

fn command() -> Command {
    let mut command = scrubbed_command();
    command.args(["--harness", "codex", "--root", HOME]);
    command
}

fn stdout(command: &mut Command) -> String {
    let output = command
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn run(args: &[&str]) -> String {
    stdout(command().args(args))
}

fn listed(output: &str) -> Vec<String> {
    let mut ids: Vec<String> = output
        .lines()
        .filter_map(|line| line.split("  session ").nth(1))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids
}

fn sorted(ids: &[&str]) -> Vec<String> {
    let mut ids: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    ids.sort();
    ids
}

fn with_reader(ids: &[&str]) -> Vec<String> {
    sorted(&[ids, READER.as_slice()].concat())
}

fn nested(child: &str) -> String {
    format!("{ROOT}/{child}")
}

#[test]
fn sessions_lists_one_row_for_each_top_level_rollout_and_names_the_harness() {
    let output = run(&["sessions"]);
    assert_eq!(
        listed(&output),
        with_reader(&[
            ROOT, ORIGINAL, REWIND, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH
        ])
    );
    assert!(
        output.ends_with("15 sessions with entries.\nScope: 15 sessions; harness codex.\n"),
        "{output}"
    );
}

#[test]
fn sessions_with_nested_adds_the_sub_agents_under_their_root() {
    let output = run(&["sessions", "--nested"]);
    let mut expected = with_reader(&[
        ROOT, ORIGINAL, REWIND, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH,
    ]);
    expected.extend([nested(WALL), nested(GATE)]);
    expected.sort();
    assert_eq!(listed(&output), expected);
    assert!(
        output.ends_with("Scope: 17 sessions; harness codex; nested sessions included.\n"),
        "{output}"
    );
}

#[test]
fn the_sub_agent_marker_is_found_only_with_nested_under_the_nested_id() {
    let without = run(&["search", "--keyword", "markersubagent", "--kinds", "all"]);
    assert!(without.starts_with("No matches"), "{without}");
    let with = run(&["search", "--keyword", "markersubagent", "--nested"]);
    assert!(
        with.contains(&format!(
            "  assistant  session {}  entry 11  ",
            nested(WALL)
        )),
        "{with}"
    );
}

#[test]
fn temporary_files_and_files_without_session_meta_are_never_read() {
    for marker in ["markertempfile", "markeroldformat"] {
        let output = run(&["search", "--keyword", marker, "--kinds", "all", "--nested"]);
        assert!(output.starts_with("No matches"), "{marker}: {output}");
        assert!(
            output.ends_with("Scope: 17 sessions; harness codex; nested sessions included.\n"),
            "{output}"
        );
    }
}

#[test]
fn one_copy_of_each_rollout_is_read() {
    for (words, session, entry) in [
        ("still damp", PAIR, "24"),
        ("Gull Tern Skiff", BOTH, "22"),
        ("harbor tides summary", COMPRESSED, "11"),
    ] {
        let output = run(&["search", "--keyword", words]);
        let hits: Vec<_> = output
            .lines()
            .filter(|line| line.contains("  entry "))
            .collect();
        assert_eq!(hits.len(), 1, "{words}: {output}");
        assert!(
            hits[0].contains(&format!("session {session}  entry {entry}  ")),
            "{words}: {output}"
        );
    }
}

#[test]
fn project_selects_sessions_by_the_working_directory_of_their_first_line() {
    let garden = sorted(&[
        ORIGINAL,
        REWIND,
        FORK,
        ARCHIVED,
        PAIR,
        COMPACTED,
        LEGACY,
        LEGACY_FAILED,
        IMPORTED,
    ]);
    let harbor = sorted(&[ROOT, COMPRESSED, BOTH, CODE_MODE, DIRECT, FAILED]);
    for (args, expected, scope) in [
        (
            vec!["--project", "/work/garden"],
            garden.clone(),
            "project /work/garden",
        ),
        (
            vec!["--project", "/work/g*"],
            garden.clone(),
            "project /work/g*",
        ),
        (
            vec!["--project", "/work/harbor/"],
            harbor.clone(),
            "project /work/harbor",
        ),
        (vec!["--project", "/work"], vec![], "project /work"),
        (
            vec!["--exclude-project", "/work/harbor"],
            garden,
            "excluding /work/harbor",
        ),
        (
            vec!["--project", "/work/*", "--exclude-project", "/work/?arden"],
            harbor,
            "project /work/*; excluding /work/?arden",
        ),
    ] {
        let output = run(&[&["sessions"], args.as_slice()].concat());
        assert_eq!(listed(&output), expected, "{args:?}");
        assert!(
            output.ends_with(&format!("; harness codex; {scope}.\n")),
            "{args:?}: {output}"
        );
    }
}

#[test]
fn a_project_brings_the_sub_agents_of_its_roots_only_with_nested() {
    let output = run(&["sessions", "--project", "/work/harbor", "--nested"]);
    let mut expected = sorted(&[ROOT, COMPRESSED, BOTH, CODE_MODE, DIRECT, FAILED]);
    expected.extend([nested(WALL), nested(GATE)]);
    expected.sort();
    assert_eq!(listed(&output), expected);
    let excluded = run(&["sessions", "--exclude-project", "/work/harbor", "--nested"]);
    assert!(!excluded.contains(WALL), "{excluded}");
}

#[test]
fn session_selects_a_root_with_its_sub_agents_with_nested_or_one_sub_agent_by_its_id() {
    assert_eq!(listed(&run(&["sessions", "--session", ROOT])), [ROOT]);
    let mut expected = vec![ROOT.to_owned(), nested(WALL), nested(GATE)];
    expected.sort();
    assert_eq!(
        listed(&run(&["sessions", "--session", ROOT, "--nested"])),
        expected
    );
    assert_eq!(
        listed(&run(&["sessions", "--session", &nested(GATE)])),
        [nested(GATE)]
    );
    assert_eq!(listed(&run(&["sessions", "--session", REWIND])), [REWIND]);
}

#[test]
fn show_opens_a_compressed_session_and_a_sub_agent_by_their_ids() {
    let shown = run(&["show", COMPRESSED, "--around", "11", "--before", "1"]);
    assert!(shown.contains("Summarize the harbor tides."), "{shown}");
    assert!(
        shown.contains("Harbor tides summary: two highs a day."),
        "{shown}"
    );
    let child = run(&["show", &nested(WALL), "--around", "11"]);
    assert!(child.contains("markersubagent"), "{child}");
}

#[test]
fn tools_reads_the_codex_store() {
    let output = run(&["tools"]);
    assert!(
        output.ends_with("Scope: 15 sessions; harness codex.\n"),
        "{output}"
    );
}

#[test]
fn project_with_a_session_directory_is_a_usage_error() {
    scrubbed_command()
        .args([
            "--harness",
            "codex",
            "--session-dir",
            "fixtures/codex/archived_sessions",
        ])
        .args(["sessions", "--project", "/work/garden"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'\n",
        );
}

#[test]
fn a_session_directory_reads_the_rollouts_directly_inside_it() {
    let output = stdout(
        scrubbed_command()
            .args([
                "--harness",
                "codex",
                "--session-dir",
                "fixtures/codex/archived_sessions",
            ])
            .arg("sessions"),
    );
    assert_eq!(listed(&output), sorted(&[ARCHIVED, BOTH]));
}

#[test]
fn in_a_codex_session_rutter_reads_codex_home_and_leaves_out_every_file_of_the_active_thread() {
    let output = stdout(
        scrubbed_command()
            .env("CODEX_HOME", HOME)
            .env("CODEX_THREAD_ID", ORIGINAL)
            .env("CODEX_SESSION_ID", ORIGINAL)
            .args(["sessions", "--nested"]),
    );
    let mut expected = with_reader(&[ROOT, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH]);
    expected.extend([nested(WALL), nested(GATE)]);
    expected.sort();
    assert_eq!(listed(&output), expected);
    assert!(
        output.ends_with(
            "Scope: 15 sessions; harness codex; nested sessions included; active session excluded.\n"
        ),
        "{output}"
    );
}

#[test]
fn a_sub_agent_caller_leaves_out_itself_and_its_root_but_not_the_other_sub_agent() {
    let output = stdout(
        command()
            .env("CODEX_THREAD_ID", WALL)
            .env("CODEX_SESSION_ID", ROOT)
            .args(["sessions", "--nested"]),
    );
    let mut expected = with_reader(&[ORIGINAL, REWIND, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH]);
    expected.push(nested(GATE));
    expected.sort();
    assert_eq!(listed(&output), expected);
    assert!(output.ends_with("active session excluded.\n"), "{output}");
}

#[test]
fn include_active_and_session_bring_the_active_thread_back() {
    for args in [vec!["--include-active"], vec!["--session", REWIND]] {
        let output = stdout(
            command()
                .env("CODEX_THREAD_ID", ORIGINAL)
                .args([&["sessions"], args.as_slice()].concat()),
        );
        assert!(output.contains(REWIND), "{args:?}: {output}");
        assert!(
            !output.contains("active session excluded"),
            "{args:?}: {output}"
        );
    }
}

#[test]
fn codex_is_the_default_harness_for_ai_agent_codex_and_its_store_is_dot_codex() {
    let home = tempfile::tempdir().unwrap();
    for (name, value) in [("AI_AGENT", "codex"), ("CODEX_THREAD_ID", ORIGINAL)] {
        scrubbed_command()
            .env("HOME", home.path())
            .env(name, value)
            .arg("sessions")
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!(
                "no session files under {}\n",
                home.path().join(".codex").display()
            ));
    }
}

#[test]
fn help_names_the_codex_detection_and_the_codex_layout() {
    let help = stdout(scrubbed_command().arg("--help"));
    for text in [
        "Default: the caller's, from AI_AGENT or CODEX_THREAD_ID, otherwise pi [possible values: pi, claude-code, codex]",
        "Root with one folder of sessions for each working directory, or a Codex home with sessions/ and archived_sessions/. Default: the harness's store",
        "Directory that holds session files directly instead of in one folder for each working directory, such as a folder of Codex rollouts",
    ] {
        assert!(help.contains(text), "{text}\n{help}");
    }
}

#[test]
fn documents_name_the_codex_harness_in_their_scope() {
    for command in ["sessions", "tools"] {
        let output = run(&["--format", "json", command]);
        let document: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(document["scope"]["harness"], "codex", "{output}");
    }
}

fn calls(output: &str) -> Vec<String> {
    let mut ids: Vec<String> = output
        .lines()
        .filter_map(|line| line.split("  call ").nth(1))
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids
}

#[test]
fn tools_errors_lists_the_direct_and_code_mode_calls_whose_failure_codex_recorded() {
    let output = run(&["tools", "--errors"]);
    assert_eq!(
        calls(&output),
        sorted(&[
            "call_direct_cat",
            "call_direct_lookup",
            "call_garden_cat",
            "call_garden_patch",
            "call_missing_update",
            "call_rose_update",
        ])
    );
    assert!(output.contains("\n6 failed calls.\n"), "{output}");
}

#[test]
fn tools_errors_full_prints_the_failure_text_of_a_failed_inner_call_after_the_script_output() {
    let output = run(&["tools", "--errors", "--full", "--call", "garden-notes.txt'"]);
    assert!(
        output.contains(&format!(
            "session {CODE_MODE}  entry 21  call call_garden_cat\n"
        )),
        "{output}"
    );
    assert!(
        output.contains(concat!(
            r#""output":"cat: garden-notes.txt: No such file or directory\n"}"#,
            "\n\n    cat: garden-notes.txt: No such file or directory\n"
        )),
        "{output}"
    );
}

#[test]
fn the_result_snippet_of_a_code_mode_call_ends_with_the_failure_text_of_its_inner_call() {
    let report =
        common::json_document(command().args(["tools", "--errors", "--call", "garden-notes.txt'"]));
    assert_eq!(report["total"], 1);
    let call = &report["calls"][0];
    assert_eq!(call["call_id"], "call_garden_cat");
    assert_eq!(call["result_entry_id"], "24");
    assert_eq!(
        call["result"],
        concat!(
            r#"Script completed Wall time 0.0 seconds Output: {"chunk_id":"2c3d4e","wall_time_s"#,
            "…",
            r#" No such file or directory\n"} cat: garden-notes.txt: No such file or directory "#,
        )
    );
}

#[test]
fn an_error_search_finds_the_failed_request_of_codex_0172_and_nothing_in_codex_0140_files() {
    let output = run(&["search", "--regex=.", "--kinds", "error"]);
    assert_eq!(
        output,
        format!(
            "1. 2026-11-25T17:00:02.007Z  error  session {FAILED}  entry 9\n    The 'harbor-model-zz' model does not exist or you do not have access to it.\n\n1 match in error.\nScope: 15 sessions; harness codex.\n"
        )
    );
}

#[test]
fn show_marks_the_compacted_line_and_a_search_finds_the_text_it_repeats_once() {
    let shown = run(&["show", COMPACTED, "--around", "35", "--before", "0"]);
    assert!(
        shown.contains("> 2026-11-25T16:00:25.300Z  entry 35\n    [Compaction: "),
        "{shown}"
    );
    let found = run(&[
        "search",
        "--keyword",
        "long sprinkler cycle",
        "--kinds",
        "all",
    ]);
    assert!(
        found.contains(&format!("  user  session {COMPACTED}  entry 19  ")),
        "{found}"
    );
    assert!(found.contains("\n1 match in "), "{found}");
}

#[test]
fn texts_that_are_not_blocks_of_the_reader_cases_are_never_found() {
    for marker in ["markerdeveloper", "markertoolsearch", "markerlate"] {
        let output = run(&["search", "--keyword", marker, "--kinds", "all", "--nested"]);
        assert!(output.starts_with("No matches"), "{marker}: {output}");
    }
}

#[test]
fn show_names_the_entries_of_a_file_without_ordinals_by_their_line_numbers() {
    let shown = run(&[
        "show", LEGACY, "--around", "6", "--before", "0", "--after", "1",
    ]);
    assert!(
        shown.contains(
            "> 2026-11-26T14:00:01.200Z  entry 6\n    user\n    Plant tulips in the garden notes and check the shed list.\n"
        ),
        "{shown}"
    );
    assert!(
        shown.contains("  2026-11-26T14:00:02.501Z  entry 10\n    assistant\n"),
        "{shown}"
    );
}
