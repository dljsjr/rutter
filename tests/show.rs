use std::path::Path;

use assert_cmd::Command;
use rutter::block::Kind;
use rutter::scope::{Location, Source};
use rutter::show::show;
use serde_json::json;

mod common;

use common::scrubbed_command;

#[test]
fn json_show_prints_the_exact_versioned_fixture_window() {
    command(Path::new("fixtures/sessions"))
        .args([
            "--format",
            "json",
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a15",
            "--before",
            "1",
            "--after",
            "0",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(concat!(
            "{\n",
            "  \"schema_version\": 1,\n",
            "  \"session_id\": \"aaaaaaaa-0000-4000-8000-000000000001\",\n",
            "  \"anchor_id\": \"a15\",\n",
            "  \"kinds\": [\n",
            "    \"user\",\n",
            "    \"assistant\",\n",
            "    \"thinking\",\n",
            "    \"tool_call\",\n",
            "    \"tool_result\",\n",
            "    \"custom_message\",\n",
            "    \"error\"\n",
            "  ],\n",
            "  \"entries\": [\n",
            "    {\n",
            "      \"id\": \"a14\",\n",
            "      \"timestamp\": \"2026-01-02T09:01:04.000Z\",\n",
            "      \"boundary\": null,\n",
            "      \"blocks\": [\n",
            "        {\n",
            "          \"kind\": \"user\",\n",
            "          \"text\": \"Echo valley signal.\"\n",
            "        }\n",
            "      ]\n",
            "    },\n",
            "    {\n",
            "      \"id\": \"a15\",\n",
            "      \"timestamp\": \"2026-01-02T09:01:05.000Z\",\n",
            "      \"boundary\": null,\n",
            "      \"blocks\": [\n",
            "        {\n",
            "          \"kind\": \"user\",\n",
            "          \"text\": \"Echo valley signal.\"\n",
            "        }\n",
            "      ]\n",
            "    }\n",
            "  ],\n",
            "  \"fork\": null\n",
            "}\n",
        ));
}

#[test]
fn show_documents_give_each_entry_its_boundary_before_its_blocks() {
    let run = |format| {
        let output = command(Path::new("fixtures/sessions"))
            .args([
                "--format",
                format,
                "show",
                "aaaaaaaa-0000-4000-8000-000000000001",
                "--around",
                "a13",
                "--before",
                "1",
                "--after",
                "0",
            ])
            .assert()
            .success()
            .stderr("")
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    };
    let json = run("json");
    assert!(json.contains(concat!(
        "      \"id\": \"a11\",\n",
        "      \"timestamp\": \"2026-01-01T09:00:11.000Z\",\n",
        "      \"boundary\": {\n",
        "        \"kind\": \"compaction\",\n",
        "        \"entry_id\": \"a1\"\n",
        "      },\n",
        "      \"blocks\": []\n",
    )));
    let document: serde_json::Value = serde_json::from_str(&json).unwrap();
    let boundaries: Vec<_> = document["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["id"].as_str().unwrap(), entry["boundary"].clone()))
        .collect();
    assert_eq!(
        boundaries,
        [
            ("a9", serde_json::Value::Null),
            ("a11", json!({"kind": "compaction", "entry_id": "a1"})),
            ("a12", json!({"kind": "branch_summary", "entry_id": null})),
            ("a13", serde_json::Value::Null),
        ]
    );
    let toon: serde_json::Value = toon_format::decode_default(&run("toon")).unwrap();
    assert_eq!(toon, document);
}

#[test]
fn toon_show_prints_the_exact_versioned_fixture_window() {
    command(Path::new("fixtures/sessions"))
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a15",
            "--before",
            "1",
            "--after",
            "0",
            "--format",
            "toon",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(concat!(
            "schema_version: 1\n",
            "session_id: aaaaaaaa-0000-4000-8000-000000000001\n",
            "anchor_id: a15\n",
            "kinds[7]: user,assistant,thinking,tool_call,tool_result,custom_message,error\n",
            "entries[2]:\n",
            "  - id: a14\n",
            "    timestamp: \"2026-01-02T09:01:04.000Z\"\n",
            "    boundary: null\n",
            "    blocks[1]{kind,text}:\n",
            "      user,Echo valley signal.\n",
            "  - id: a15\n",
            "    timestamp: \"2026-01-02T09:01:05.000Z\"\n",
            "    boundary: null\n",
            "    blocks[1]{kind,text}:\n",
            "      user,Echo valley signal.\n",
            "fork: null\n",
        ));
}

#[test]
fn toon_show_decodes_to_the_same_json_for_both_harnesses_with_ordered_blocks() {
    for (harness, root, session_id, anchor, blocks) in [
        (
            "pi",
            "fixtures/sessions",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a5",
            json!([
                {"kind":"assistant", "text":"Shared orchard ＦＵＬＬＷＩＤＴＨ."},
                {"kind":"thinking", "text":"markerthinking"},
                {"kind":"tool_call", "text":"read {\"path\":\"markertoolcall\"}"}
            ]),
        ),
        (
            "claude-code",
            "fixtures/claude-code/projects",
            "11111111-0000-4000-8000-000000000001",
            "a09",
            json!([
                {"kind":"thinking", "text":"Quiet harbor thought."},
                {"kind":"assistant", "text":"Garden answer."},
                {"kind":"tool_call", "text":"Bash {\"command\":\"ls\"}"}
            ]),
        ),
    ] {
        let run = |format| {
            command(Path::new(root))
                .args([
                    "--harness",
                    harness,
                    "--format",
                    format,
                    "show",
                    session_id,
                    "--around",
                    anchor,
                    "--before",
                    "0",
                    "--after",
                    "0",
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
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["session_id"], session_id);
        assert_eq!(json["anchor_id"], anchor);
        assert_eq!(json["entries"].as_array().unwrap().len(), 1);
        assert_eq!(json["entries"][0]["id"], anchor);
        assert_eq!(json["entries"][0]["blocks"], blocks);
        assert_eq!(json["fork"], serde_json::Value::Null);
    }
}

#[test]
fn structured_show_reports_the_canonical_selection_in_both_formats() {
    for format in ["json", "toon"] {
        for options in [
            vec![
                "--kinds",
                "assistant,tool_call",
                "--kinds",
                "user,user",
                "--exclude",
                "tool_call",
            ],
            vec![
                "--kinds",
                "all",
                "--exclude",
                "thinking,tool_call",
                "--exclude",
                "tool_result,custom_message",
            ],
        ] {
            let output = command(Path::new("fixtures/sessions"))
                .args([
                    "--format",
                    format,
                    "show",
                    "aaaaaaaa-0000-4000-8000-000000000001",
                    "--around",
                    "a5",
                    "--before",
                    "0",
                    "--after",
                    "0",
                ])
                .args(options)
                .assert()
                .success()
                .stderr("")
                .get_output()
                .stdout
                .clone();
            let document: serde_json::Value = if format == "json" {
                serde_json::from_slice(&output).unwrap()
            } else {
                toon_format::decode_default(std::str::from_utf8(&output).unwrap()).unwrap()
            };
            assert_eq!(document["kinds"], json!(["user", "assistant"]), "{format}");
        }
    }
}

#[test]
fn json_show_keeps_an_empty_anchor_and_reports_sorted_fork_children() {
    let root = session(&[
        json!({"type":"label", "id":"fork", "timestamp":"2026-01-01T09:00:00.000Z"}),
        json!({"type":"message", "id":"z", "parentId":"fork", "timestamp":"2026-01-01T09:00:01.000Z", "message":{"role":"user", "content":"z"}}),
        json!({"type":"message", "id":"a", "parentId":"fork", "timestamp":"2026-01-01T09:00:02.000Z", "message":{"role":"user", "content":"a"}}),
    ]);
    let output = command(root.path())
        .args([
            "--format", "json", "show", "session", "--around", "fork", "--before", "0", "--after",
            "1",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(
        document,
        json!({
            "schema_version":1,
            "session_id":"session",
            "anchor_id":"fork",
            "kinds":Kind::SHOWN,
            "entries":[{"id":"fork", "timestamp":"2026-01-01T09:00:00.000Z", "boundary":null, "blocks":[]}],
            "fork":{"entry_id":"fork", "children":["a", "z"]}
        })
    );
}

#[test]
fn structured_show_preserves_complete_multiline_text_and_whitespace() {
    let text = format!(
        "  École\r\n\r\n{}\nlighthouse  \n",
        "long text 🦊 ".repeat(80)
    );
    let root = session(&[
        json!({"type":"message", "id":"anchor", "timestamp":"2026-01-01T09:00:00.000Z", "message":{"role":"assistant", "content":text}}),
    ]);
    for format in ["json", "toon"] {
        let output = command(root.path())
            .args([
                "show", "session", "--around", "anchor", "--before", "0", "--after", "0",
                "--format", format,
            ])
            .assert()
            .success()
            .stderr("")
            .get_output()
            .stdout
            .clone();
        let document: serde_json::Value = if format == "json" {
            serde_json::from_slice(&output).unwrap()
        } else {
            toon_format::decode_default(std::str::from_utf8(&output).unwrap()).unwrap()
        };
        assert_eq!(document["entries"][0]["blocks"][0]["text"], text);
    }
}

#[test]
fn json_show_errors_stay_plain_text_on_stderr_without_stdout() {
    for (session_id, anchor, error) in [
        (
            "missing",
            "a15",
            "session missing not found under fixtures/sessions\n",
        ),
        (
            "aaaaaaaa-0000-4000-8000-000000000001",
            "missing",
            "entry missing not found in session aaaaaaaa-0000-4000-8000-000000000001\n",
        ),
    ] {
        command(Path::new("fixtures/sessions"))
            .args(["--format", "json", "show", session_id, "--around", anchor])
            .assert()
            .code(1)
            .stdout("")
            .stderr(error);
    }
}

#[test]
fn show_kinds_keeps_only_requested_blocks_from_a_mixed_anchor() {
    command(Path::new("fixtures/sessions"))
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a5",
            "--before",
            "0",
            "--after",
            "0",
            "--kinds",
            "tool_call",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(predicates::str::ends_with(concat!(
            "> 2026-01-01T09:00:05.000Z  entry a5\n",
            "    tool_call\n",
            "    read {\"path\":\"markertoolcall\"}\n\n",
        )));
}

#[test]
fn show_exclude_without_kinds_preserves_other_claude_code_blocks() {
    command(Path::new("fixtures/claude-code/projects"))
        .args([
            "--harness",
            "claude-code",
            "show",
            "11111111-0000-4000-8000-000000000001",
            "--around",
            "a09",
            "--before",
            "0",
            "--after",
            "0",
            "--exclude",
            "assistant",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(predicates::str::ends_with(concat!(
            "> 2026-01-01T09:00:09.000Z  entry a09\n",
            "    thinking\n",
            "    Quiet harbor thought.\n",
            "    tool_call\n",
            "    Bash {\"command\":\"ls\"}\n\n",
        )));
}

#[test]
fn selecting_every_kind_preserves_default_text_and_all_names_its_selection() {
    let run = |options: &[&str]| {
        command(Path::new("fixtures/sessions"))
            .args([
                "show",
                "aaaaaaaa-0000-4000-8000-000000000001",
                "--around",
                "a5",
            ])
            .args(options)
            .assert()
            .success()
            .stderr("")
            .get_output()
            .stdout
            .clone()
    };
    let default = String::from_utf8(run(&[])).unwrap();
    assert_eq!(
        String::from_utf8(run(&["--kinds", "all,error"])).unwrap(),
        default
    );
    assert_eq!(
        String::from_utf8(run(&[
            "--kinds",
            "error,custom_message,tool_result,tool_call,thinking,assistant,user",
        ]))
        .unwrap(),
        default
    );
    let (header, rest) = default.split_once('\n').unwrap();
    assert_eq!(
        String::from_utf8(run(&["--kinds", "all"])).unwrap(),
        format!(
            "{header}\nKinds: user, assistant, thinking, tool_call, tool_result, custom_message.\n{rest}"
        )
    );
}

#[test]
fn excluding_the_only_kind_in_a_nested_anchor_keeps_the_placeholder() {
    command(Path::new("fixtures/sessions"))
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f",
            "--around",
            "c1",
            "--exclude",
            "user",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(predicates::str::ends_with(concat!(
            "> 2026-01-03T09:00:01.000Z  entry c1\n",
            "    [No conversation text.]\n\n",
        )));
}

#[test]
fn public_show_returns_the_complete_anchor_without_search_output() {
    assert_eq!(
        show(
            &Source {
                harness: rutter::harness::Harness::Pi,
                location: Location::Root(Path::new("fixtures/sessions").to_path_buf())
            },
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a5",
            0,
            0,
            &Kind::SHOWN,
            rutter::format::Format::Text,
        )
        .unwrap(),
        concat!(
            "Session aaaaaaaa-0000-4000-8000-000000000001 around entry a5\n",
            "> 2026-01-01T09:00:05.000Z  entry a5\n",
            "    assistant\n",
            "    Shared orchard ＦＵＬＬＷＩＤＴＨ.\n",
            "    thinking\n",
            "    markerthinking\n",
            "    tool_call\n",
            "    read {\"path\":\"markertoolcall\"}\n\n",
        )
    );
}

fn session(entries: &[serde_json::Value]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("project")).unwrap();
    let lines = entries
        .iter()
        .map(serde_json::Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(root.path().join("project/time_session.jsonl"), lines).unwrap();
    root
}

fn command(root: &Path) -> Command {
    let mut command = crate::scrubbed_command();
    command.arg("--root").arg(root);
    command
}

#[test]
fn search_coordinates_show_complete_multiline_text_with_a_zero_window_without_changing_source() {
    let long_line = "long text 🦊 ".repeat(80);
    let text = format!("  École\r\n\r\n{long_line}\nlighthouse  \n");
    let root = session(&[
        json!({"type":"message","id":"before","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"before"}}),
        json!({"type":"message","id":"anchor","parentId":"before","timestamp":"time","message":{"role":"assistant","content":text}}),
        json!({"type":"message","id":"after","parentId":"anchor","timestamp":"2026-01-01T09:00:02.000Z","message":{"role":"user","content":"after"}}),
    ]);
    let file = root.path().join("project/time_session.jsonl");
    let original = std::fs::read(&file).unwrap();
    let search = command(root.path())
        .args(["search", "--keyword", "lighthouse"])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let search = String::from_utf8(search).unwrap();
    let hit = search.lines().next().unwrap();
    let (_, coordinates) = hit.split_once("  session ").unwrap();
    let (session_id, coordinates) = coordinates.split_once("  entry ").unwrap();
    let (entry_id, _) = coordinates.split_once("  score ").unwrap();
    assert_eq!((session_id, entry_id), ("session", "anchor"));
    command(root.path())
        .args([
            "show", session_id, "--around", entry_id, "--before", "0", "--after", "0",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(format!(
            "Session session around entry anchor\n> time  entry anchor\n    assistant\n      École\r\n    \r\n    {long_line}\n    lighthouse  \n\n"
        ));
    assert_eq!(std::fs::read(file).unwrap(), original);
}

fn show_text(root: &Path, anchor: &str, options: &[&str]) -> String {
    let output = command(root)
        .args(["show", "session", "--around", anchor])
        .args(options)
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn entry_ids(output: &str) -> Vec<&str> {
    output
        .lines()
        .filter_map(|line| line.split_once("  entry ").map(|(_, id)| id))
        .collect()
}

#[test]
fn default_window_follows_five_conversation_entries_each_way_not_blocks_or_file_order() {
    let entries: Vec<_> = (0_usize..13)
        .rev()
        .map(|index| {
            json!({
                "type":"message",
                "id":format!("e{index}"),
                "parentId":index.checked_sub(1).map(|parent| format!("e{parent}")),
                "timestamp":format!("time-{}", 13 - index),
                "message":{"role":"assistant","content":[
                    {"type":"text","text":format!("first {index}")},
                    {"type":"text","text":format!("second {index}")}
                ]}
            })
        })
        .collect();
    let root = session(&entries);
    let output = show_text(root.path(), "e6", &[]);
    assert_eq!(
        entry_ids(&output),
        [
            "e1", "e2", "e3", "e4", "e5", "e6", "e7", "e8", "e9", "e10", "e11"
        ]
    );
    assert_eq!(output.matches("    assistant\n").count(), 22);
    assert!(output.contains("> time-7  entry e6\n"));
}

#[test]
fn custom_window_skips_metadata_but_keeps_an_empty_anchor() {
    let output = command(Path::new("fixtures/sessions"))
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a10",
            "--before",
            "2",
            "--after",
            "1",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let output = String::from_utf8(output).unwrap();
    assert_eq!(entry_ids(&output), ["a6", "a9", "a10", "a11", "a12", "a13"]);
    assert!(
        output.contains("> 2026-01-01T09:00:10.000Z  entry a10\n    [No conversation text.]\n\n")
    );
    for excluded in [
        "markercustom\n",
        "markercompaction",
        "markerbranchsummary",
        "markerbash",
        "markersystem",
    ] {
        assert!(!output.contains(excluded), "{output}");
    }
}

#[test]
fn forward_window_reports_sorted_immediate_fork_ids_only_if_more_context_is_needed() {
    let root = session(&[
        json!({"type":"message","id":"anchor","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}),
        json!({"type":"message","id":"next","parentId":"anchor","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"assistant","content":"next"}}),
        json!({"type":"label","id":"fork","parentId":"next","timestamp":"2026-01-01T09:00:02.000Z"}),
        json!({"type":"message","id":"z","parentId":"fork","timestamp":"2026-01-01T09:00:03.000Z","message":{"role":"user","content":"never choose this branch"}}),
        json!({"type":"label","id":"a","parentId":"fork","timestamp":"2026-01-01T09:00:04.000Z"}),
        json!({"type":"message","id":"deep","parentId":"a","timestamp":"2026-01-01T09:00:05.000Z","message":{"role":"user","content":"never choose this descendant"}}),
    ]);
    let anchor_only = show_text(root.path(), "anchor", &["--before", "0", "--after", "0"]);
    assert_eq!(entry_ids(&anchor_only), ["anchor"]);
    assert!(!anchor_only.contains("Stopped at fork"));
    let completed = show_text(root.path(), "anchor", &["--before", "0", "--after", "1"]);
    assert_eq!(entry_ids(&completed), ["anchor", "next"]);
    assert!(!completed.contains("Stopped at fork"));
    let forked = show_text(root.path(), "anchor", &["--before", "0", "--after", "2"]);
    assert_eq!(entry_ids(&forked), ["anchor", "next"]);
    assert!(forked.ends_with("Stopped at fork fork. Continuations: a, z.\n"));
    assert!(!forked.contains("never choose"));
}

#[test]
fn forward_traversal_reports_a_fork_even_if_only_one_child_has_a_selected_kind() {
    let root = session(&[
        json!({"type":"message","id":"anchor","timestamp":"t1","message":{"role":"user","content":"anchor"}}),
        json!({"type":"message","id":"fork","parentId":"anchor","timestamp":"t2","message":{"role":"toolResult","content":"unselected fork"}}),
        json!({"type":"message","id":"z","parentId":"fork","timestamp":"t3","message":{"role":"user","content":"never follow this branch"}}),
        json!({"type":"message","id":"a","parentId":"fork","timestamp":"t4","message":{"role":"toolResult","content":"unselected child"}}),
    ]);
    let output = show_text(
        root.path(),
        "anchor",
        &["--before", "0", "--after", "1", "--kinds", "user"],
    );
    assert_eq!(entry_ids(&output), ["anchor"]);
    assert!(output.ends_with("Stopped at fork fork. Continuations: a, z.\n"));
}

#[test]
fn missing_session_and_anchor_errors_reach_stderr_without_partial_output() {
    let root = session(&[
        json!({"type":"message","id":"anchor","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}),
    ]);
    for (session_id, anchor_id) in [("missing-session", "anchor"), ("session", "missing-anchor")] {
        let error = show(
            &Source {
                harness: rutter::harness::Harness::Pi,
                location: Location::Root(root.path().to_path_buf()),
            },
            session_id,
            anchor_id,
            0,
            0,
            &Kind::ALL,
            rutter::format::Format::Text,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains(session_id), "{error}");
        if session_id == "session" {
            assert!(error.contains(anchor_id), "{error}");
        }
        command(root.path())
            .args([
                "show", session_id, "--around", anchor_id, "--before", "0", "--after", "0",
            ])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!("{error}\n"));
    }
}

fn tools_show(anchor: &str, options: &[&str]) -> String {
    let output = command(Path::new("fixtures/tools/pi"))
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000093",
            "--around",
            anchor,
        ])
        .args(options)
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn show_prints_a_failed_request_by_default_and_spends_the_count() {
    let output = tools_show("p10", &["--before", "1", "--after", "0"]);
    assert_eq!(
        output,
        concat!(
            "Session aaaaaaaa-0000-4000-8000-000000000093 around entry p10\n",
            "  2026-01-03T09:00:09.000Z  entry p09\n",
            "    error\n",
            "    429 rate limit markerratelimit\n\n",
            "> 2026-01-03T09:00:10.000Z  entry p10\n",
            "    user\n",
            "    Wait for the limit.\n\n",
        )
    );
    let narrowed = tools_show(
        "p10",
        &["--before", "1", "--after", "0", "--kinds", "user,assistant"],
    );
    assert_eq!(entry_ids(&narrowed), ["p07", "p10"]);
    assert!(!narrowed.contains("markerratelimit"));
    assert!(!tools_show("p08", &["--before", "0", "--after", "0"]).contains("markerretried"));
    assert!(!tools_show("p06", &["--before", "0", "--after", "0"]).contains("markeraborted"));
}

#[test]
fn show_names_a_selection_of_all_because_the_default_includes_error() {
    let default = tools_show("p09", &["--before", "0", "--after", "0"]);
    assert!(!default.contains("Kinds:"), "{default}");
    let all = tools_show("p09", &["--before", "0", "--after", "0", "--kinds", "all"]);
    assert!(
        all.starts_with(concat!(
            "Session aaaaaaaa-0000-4000-8000-000000000093 around entry p09\n",
            "Kinds: user, assistant, thinking, tool_call, tool_result, custom_message.\n",
            "> 2026-01-03T09:00:09.000Z  entry p09\n",
            "    [No conversation text.]\n",
        )),
        "{all}"
    );
}
