use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::{assert_usage_error, json_document, scrubbed_command};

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

fn run(args: &[&str]) -> Value {
    json_document(command().args(args))
}

fn sorted_ids(values: &Value, key: &str) -> Vec<String> {
    let mut ids: Vec<String> = values
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value[key].as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    ids
}

fn listed(document: &Value) -> Vec<String> {
    sorted_ids(&document["sessions"], "session_id")
}

fn hits(document: &Value) -> Vec<Value> {
    document["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| json!([hit["kind"], hit["session_id"], hit["entry_id"]]))
        .collect()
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

fn entry<'a>(document: &'a Value, id: &str) -> &'a Value {
    document["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .unwrap()
}

#[test]
fn sessions_lists_one_row_for_each_top_level_rollout_and_names_the_harness() {
    let document = run(&["sessions"]);
    assert_eq!(
        listed(&document),
        with_reader(&[
            ROOT, ORIGINAL, REWIND, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH
        ])
    );
    assert_eq!(document["total"], 15);
    assert_eq!(document["scope"]["sessions"], 15);
    assert_eq!(document["scope"]["harness"], "codex");
    assert_eq!(document["scope"]["nested"], false);
}

#[test]
fn sessions_with_nested_adds_the_sub_agents_under_their_root() {
    let document = run(&["sessions", "--nested"]);
    let mut expected = with_reader(&[
        ROOT, ORIGINAL, REWIND, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH,
    ]);
    expected.extend([nested(WALL), nested(GATE)]);
    expected.sort();
    assert_eq!(listed(&document), expected);
    assert_eq!(document["scope"]["sessions"], 17);
    assert_eq!(document["scope"]["harness"], "codex");
    assert_eq!(document["scope"]["nested"], true);
}

#[test]
fn the_sub_agent_marker_is_found_only_with_nested_under_the_nested_id() {
    let without = run(&["search", "--keyword", "markersubagent", "--kinds", "all"]);
    assert_eq!(without["total"], 0);
    let with = run(&["search", "--keyword", "markersubagent", "--nested"]);
    assert_eq!(hits(&with), [json!(["assistant", nested(WALL), "11"])]);
}

#[test]
fn temporary_files_and_files_without_session_meta_are_never_read() {
    for marker in ["markertempfile", "markeroldformat"] {
        let document = run(&["search", "--keyword", marker, "--kinds", "all", "--nested"]);
        assert_eq!(document["total"], 0, "{marker}");
        assert_eq!(document["scope"]["sessions"], 17, "{marker}");
        assert_eq!(document["scope"]["harness"], "codex", "{marker}");
        assert_eq!(document["scope"]["nested"], true, "{marker}");
    }
}

#[test]
fn one_copy_of_each_rollout_is_read() {
    for (words, session, entry) in [
        ("still damp", PAIR, "24"),
        ("Gull Tern Skiff", BOTH, "22"),
        ("harbor tides summary", COMPRESSED, "11"),
    ] {
        let document = run(&["search", "--keyword", words]);
        assert_eq!(document["total"], 1, "{words}");
        assert_eq!(document["hits"][0]["session_id"], session, "{words}");
        assert_eq!(document["hits"][0]["entry_id"], entry, "{words}");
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
    for (args, expected, project, excluded) in [
        (
            vec!["--project", "/work/garden"],
            garden.clone(),
            json!("/work/garden"),
            json!([]),
        ),
        (
            vec!["--project", "/work/g*"],
            garden.clone(),
            json!("/work/g*"),
            json!([]),
        ),
        (
            vec!["--project", "/work/harbor/"],
            harbor.clone(),
            json!("/work/harbor"),
            json!([]),
        ),
        (
            vec!["--project", "/work"],
            vec![],
            json!("/work"),
            json!([]),
        ),
        (
            vec!["--exclude-project", "/work/harbor"],
            garden,
            Value::Null,
            json!(["/work/harbor"]),
        ),
        (
            vec!["--project", "/work/*", "--exclude-project", "/work/?arden"],
            harbor,
            json!("/work/*"),
            json!(["/work/?arden"]),
        ),
    ] {
        let document = run(&[&["sessions"], args.as_slice()].concat());
        assert_eq!(listed(&document), expected, "{args:?}");
        assert_eq!(document["scope"]["harness"], "codex", "{args:?}");
        assert_eq!(document["scope"]["project"], project, "{args:?}");
        assert_eq!(document["scope"]["exclude_projects"], excluded, "{args:?}");
    }
}

#[test]
fn a_project_brings_the_sub_agents_of_its_roots_only_with_nested() {
    let document = run(&["sessions", "--project", "/work/harbor", "--nested"]);
    let mut expected = sorted(&[ROOT, COMPRESSED, BOTH, CODE_MODE, DIRECT, FAILED]);
    expected.extend([nested(WALL), nested(GATE)]);
    expected.sort();
    assert_eq!(listed(&document), expected);
    let excluded = run(&["sessions", "--exclude-project", "/work/harbor", "--nested"]);
    assert!(!listed(&excluded).contains(&nested(WALL)));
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
    assert_eq!(shown["session_id"], COMPRESSED);
    assert_eq!(
        entry(&shown, "8")["blocks"],
        json!([{"kind": "user", "text": "Summarize the harbor tides."}])
    );
    assert_eq!(
        entry(&shown, "11")["blocks"],
        json!([{"kind": "assistant", "text": "Harbor tides summary: two highs a day."}])
    );
    let child = run(&["show", &nested(WALL), "--around", "11"]);
    assert_eq!(child["session_id"], nested(WALL));
    assert_eq!(
        entry(&child, "11")["blocks"],
        json!([{"kind": "assistant", "text": "Harbor helper checked the wall markersubagent."}])
    );
}

#[test]
fn tools_reads_the_codex_store() {
    let document = run(&["tools"]);
    assert_eq!(document["total"], 17);
    assert_eq!(document["scope"]["sessions"], 15);
    assert_eq!(document["scope"]["harness"], "codex");
}

#[test]
fn project_with_a_session_directory_is_a_usage_error() {
    assert_usage_error(
        scrubbed_command()
            .args([
                "--harness",
                "codex",
                "--session-dir",
                "fixtures/codex/archived_sessions",
            ])
            .args(["sessions", "--project", "/work/garden"]),
    );
}

#[test]
fn a_session_directory_reads_the_rollouts_directly_inside_it() {
    let document = json_document(
        scrubbed_command()
            .args([
                "--harness",
                "codex",
                "--session-dir",
                "fixtures/codex/archived_sessions",
            ])
            .arg("sessions"),
    );
    assert_eq!(listed(&document), sorted(&[ARCHIVED, BOTH]));
}

#[test]
fn in_a_codex_session_rutter_reads_codex_home_and_leaves_out_every_file_of_the_active_thread() {
    let document = json_document(
        scrubbed_command()
            .env("CODEX_HOME", HOME)
            .env("CODEX_THREAD_ID", ORIGINAL)
            .env("CODEX_SESSION_ID", ORIGINAL)
            .args(["sessions", "--nested"]),
    );
    let mut expected = with_reader(&[ROOT, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH]);
    expected.extend([nested(WALL), nested(GATE)]);
    expected.sort();
    assert_eq!(listed(&document), expected);
    let scope = &document["scope"];
    assert_eq!(scope["sessions"], 15);
    assert_eq!(scope["harness"], "codex");
    assert_eq!(scope["nested"], true);
    assert_eq!(scope["active_excluded"], true);
}

#[test]
fn a_sub_agent_caller_leaves_out_itself_and_its_root_but_not_the_other_sub_agent() {
    let document = json_document(
        command()
            .env("CODEX_THREAD_ID", WALL)
            .env("CODEX_SESSION_ID", ROOT)
            .args(["sessions", "--nested"]),
    );
    let mut expected = with_reader(&[ORIGINAL, REWIND, FORK, ARCHIVED, COMPRESSED, PAIR, BOTH]);
    expected.push(nested(GATE));
    expected.sort();
    assert_eq!(listed(&document), expected);
    assert_eq!(document["scope"]["active_excluded"], true);
}

#[test]
fn include_active_and_session_bring_the_active_thread_back() {
    for args in [vec!["--include-active"], vec!["--session", REWIND]] {
        let document = json_document(
            command()
                .env("CODEX_THREAD_ID", ORIGINAL)
                .args([&["sessions"], args.as_slice()].concat()),
        );
        assert!(listed(&document).contains(&REWIND.to_owned()), "{args:?}");
        assert_eq!(document["scope"]["active_excluded"], false, "{args:?}");
    }
}

#[test]
fn codex_is_the_default_harness_for_ai_agent_codex_and_its_store_is_dot_codex() {
    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join(".codex/sessions/2026/11/15");
    std::fs::create_dir_all(&sessions).unwrap();
    let rollout = "rollout-2026-11-15T11-00-00-01a18c48-3c80-7000-8000-000000000006.jsonl";
    std::fs::copy(
        format!("{HOME}/archived_sessions/{rollout}"),
        sessions.join(rollout),
    )
    .unwrap();
    for (name, value) in [("AI_AGENT", "codex"), ("CODEX_THREAD_ID", ORIGINAL)] {
        let document = json_document(
            scrubbed_command()
                .env("HOME", home.path())
                .env(name, value)
                .arg("sessions"),
        );
        assert_eq!(document["scope"]["harness"], "codex", "{name}");
        assert_eq!(listed(&document), [ARCHIVED], "{name}");
    }
}

#[test]
fn documents_name_the_codex_harness_in_their_scope() {
    for command in ["sessions", "tools"] {
        let document = run(&[command]);
        assert_eq!(document["scope"]["harness"], "codex", "{command}");
    }
}

#[test]
fn tools_errors_lists_the_direct_and_code_mode_calls_whose_failure_codex_recorded() {
    let document = run(&["tools", "--errors"]);
    assert_eq!(
        sorted_ids(&document["calls"], "call_id"),
        sorted(&[
            "call_direct_cat",
            "call_direct_lookup",
            "call_garden_cat",
            "call_garden_patch",
            "call_missing_update",
            "call_rose_update",
        ])
    );
    assert_eq!(document["total"], 6);
}

#[test]
fn tools_errors_full_gives_the_failure_text_of_a_failed_inner_call_after_the_script_output() {
    let document = run(&["tools", "--errors", "--full", "--call", "garden-notes.txt'"]);
    assert_eq!(document["total"], 1);
    let call = &document["calls"][0];
    assert_eq!(call["session_id"], CODE_MODE);
    assert_eq!(call["entry_id"], "21");
    assert_eq!(call["call_id"], "call_garden_cat");
    assert_eq!(
        call["result"],
        concat!(
            "Script completed\nWall time 0.0 seconds\nOutput:\n\n\n",
            r#"{"chunk_id":"2c3d4e","wall_time_seconds":0.0,"exit_code":1,"original_token_count":7,"output":"cat: garden-notes.txt: No such file or directory\n"}"#,
            "\n\ncat: garden-notes.txt: No such file or directory\n",
        )
    );
}

#[test]
fn tools_inner_finds_codex_output_and_names_the_inferred_script_entry() {
    let document = run(&[
        "tools",
        "--inner",
        "--tool",
        "exec_command",
        "--call=garden-notes\\.txt",
        "--result=No such file",
        "--errors",
        "--full",
    ]);
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["total"], 1);
    let call = &document["calls"][0];
    assert_eq!(call["session_id"], CODE_MODE);
    assert_eq!(call["record_id"], "23");
    assert_eq!(
        call["parent"],
        json!({"call_id": "call_garden_cat", "entry_id": "21", "attribution": "inferred"})
    );
    assert_eq!(
        call["result"],
        "cat: garden-notes.txt: No such file or directory\n"
    );
}

#[test]
fn the_result_snippet_of_a_code_mode_call_ends_with_the_failure_text_of_its_inner_call() {
    let document = run(&["tools", "--errors", "--call", "garden-notes.txt'"]);
    assert_eq!(document["total"], 1);
    let call = &document["calls"][0];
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
    let document = run(&["search", "--regex=.", "--kinds", "error"]);
    assert_eq!(document["total"], 1);
    assert_eq!(document["searched"], json!(["error"]));
    let hit = &document["hits"][0];
    assert_eq!(hit["session_id"], FAILED);
    assert_eq!(hit["entry_id"], "9");
    assert_eq!(hit["timestamp"], "2026-11-25T17:00:02.007Z");
    assert_eq!(hit["kind"], "error");
    assert_eq!(
        hit["snippet"],
        "The 'harbor-model-zz' model does not exist or you do not have access to it."
    );
    assert_eq!(document["scope"]["sessions"], 15);
    assert_eq!(document["scope"]["harness"], "codex");
}

#[test]
fn show_marks_the_compacted_line_and_a_search_finds_the_text_it_repeats_once() {
    let shown = run(&["show", COMPACTED, "--around", "35", "--before", "0"]);
    let compacted = entry(&shown, "35");
    assert_eq!(compacted["timestamp"], "2026-11-25T16:00:25.300Z");
    assert_eq!(
        compacted["boundary"],
        json!({"kind": "compaction", "entry_id": null})
    );
    let found = run(&[
        "search",
        "--keyword",
        "long sprinkler cycle",
        "--kinds",
        "all",
    ]);
    assert_eq!(hits(&found), [json!(["user", COMPACTED, "19"])]);
    assert_eq!(found["total"], 1);
}

#[test]
fn texts_that_are_not_blocks_of_the_reader_cases_are_never_found() {
    for marker in ["markerdeveloper", "markertoolsearch", "markerlate"] {
        let document = run(&["search", "--keyword", marker, "--kinds", "all", "--nested"]);
        assert_eq!(document["total"], 0, "{marker}");
    }
}

#[test]
fn show_names_the_entries_of_a_file_without_ordinals_by_their_line_numbers() {
    let shown = run(&[
        "show", LEGACY, "--around", "6", "--before", "0", "--after", "1",
    ]);
    assert_eq!(shown["anchor_id"], "6");
    let ids: Vec<_> = shown["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["6", "10"]);
    assert_eq!(entry(&shown, "6")["timestamp"], "2026-11-26T14:00:01.200Z");
    assert_eq!(
        entry(&shown, "6")["blocks"],
        json!([{"kind": "user", "text": "Plant tulips in the garden notes and check the shed list."}])
    );
    assert_eq!(entry(&shown, "10")["timestamp"], "2026-11-26T14:00:02.501Z");
    assert_eq!(entry(&shown, "10")["blocks"][0]["kind"], "assistant");
}
