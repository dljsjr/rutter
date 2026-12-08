use std::path::Path;

use assert_cmd::Command;
use rutter::block::Kind;
use rutter::error::Error;
use rutter::scope::{Location, Source};
use rutter::show::show;
use serde_json::{Value, json};

mod common;

use common::{assert_runtime_error, json_document, toon_document};

fn entry(id: &str, timestamp: &str, blocks: Value) -> Value {
    json!({"id": id, "timestamp": timestamp, "boundary": null, "blocks": blocks})
}

fn fixture_window() -> Value {
    json!({
        "schema_version": 1,
        "session_id": "aaaaaaaa-0000-4000-8000-000000000001",
        "anchor_id": "a15",
        "kinds": Kind::SHOWN,
        "entries": [
            entry("a14", "2026-01-02T09:01:04.000Z", json!([{"kind": "user", "text": "Echo valley signal."}])),
            entry("a15", "2026-01-02T09:01:05.000Z", json!([{"kind": "user", "text": "Echo valley signal."}])),
        ],
        "fork": null
    })
}

fn fixture_window_command() -> Command {
    let mut command = command(Path::new("fixtures/sessions"));
    command.args([
        "show",
        "aaaaaaaa-0000-4000-8000-000000000001",
        "--around",
        "a15",
        "--before",
        "1",
        "--after",
        "0",
    ]);
    command
}

#[test]
fn json_show_prints_the_exact_versioned_fixture_window() {
    assert_eq!(
        json_document(&mut fixture_window_command()),
        fixture_window()
    );
}

#[test]
fn toon_show_decodes_to_the_exact_versioned_fixture_window() {
    assert_eq!(
        toon_document(&mut fixture_window_command()),
        fixture_window()
    );
}

#[test]
fn show_documents_give_each_entry_its_boundary_before_its_blocks() {
    let command = || {
        let mut command = command(Path::new("fixtures/sessions"));
        command.args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a13",
            "--before",
            "1",
            "--after",
            "0",
        ]);
        command
    };
    let document = json_document(&mut command());
    assert_eq!(
        document["entries"],
        json!([
            entry("a9", "2026-01-01T09:00:09.000Z", json!([{"kind": "custom_message", "text": "markercustommessage"}])),
            {
                "id": "a11",
                "timestamp": "2026-01-01T09:00:11.000Z",
                "boundary": {"kind": "compaction", "entry_id": "a1"},
                "blocks": []
            },
            {
                "id": "a12",
                "timestamp": "2026-01-01T09:00:12.000Z",
                "boundary": {"kind": "branch_summary", "entry_id": null},
                "blocks": []
            },
            entry("a13", "2026-01-02T09:00:03.000Z", json!([{"kind": "user", "text": "Twin harbor signal."}])),
        ])
    );
    assert_eq!(toon_document(&mut command()), document);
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
        let command = || {
            let mut command = command(Path::new(root));
            command.args([
                "--harness",
                harness,
                "show",
                session_id,
                "--around",
                anchor,
                "--before",
                "0",
                "--after",
                "0",
            ]);
            command
        };
        let json = json_document(&mut command());
        let toon = toon_document(&mut command());
        assert_eq!(toon, json);
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["session_id"], session_id);
        assert_eq!(json["anchor_id"], anchor);
        assert_eq!(json["entries"].as_array().unwrap().len(), 1);
        assert_eq!(json["entries"][0]["id"], anchor);
        assert_eq!(json["entries"][0]["blocks"], blocks);
        assert_eq!(json["fork"], Value::Null);
    }
}

#[test]
fn structured_show_reports_the_canonical_selection_in_both_formats() {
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
        let command = || {
            let mut command = command(Path::new("fixtures/sessions"));
            command
                .args([
                    "show",
                    "aaaaaaaa-0000-4000-8000-000000000001",
                    "--around",
                    "a5",
                    "--before",
                    "0",
                    "--after",
                    "0",
                ])
                .args(&options);
            command
        };
        for document in [json_document(&mut command()), toon_document(&mut command())] {
            assert_eq!(
                document["kinds"],
                json!(["user", "assistant"]),
                "{options:?}"
            );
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
    let document = json_document(command(root.path()).args([
        "show", "session", "--around", "fork", "--before", "0", "--after", "1",
    ]));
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
    let command = || {
        let mut command = command(root.path());
        command.args([
            "show", "session", "--around", "anchor", "--before", "0", "--after", "0",
        ]);
        command
    };
    for document in [json_document(&mut command()), toon_document(&mut command())] {
        assert_eq!(document["entries"][0]["blocks"][0]["text"], text);
    }
}

#[test]
fn json_show_errors_stay_plain_text_on_stderr_without_stdout() {
    for (session_id, anchor) in [
        ("missing", "a15"),
        ("aaaaaaaa-0000-4000-8000-000000000001", "missing"),
    ] {
        let stderr = assert_runtime_error(
            command(Path::new("fixtures/sessions"))
                .args(["--format", "json", "show", session_id, "--around", anchor]),
        );
        assert!(serde_json::from_slice::<Value>(&stderr).is_err());
    }
}

#[test]
fn show_kinds_keeps_only_requested_blocks_from_a_mixed_anchor() {
    let document = json_document(command(Path::new("fixtures/sessions")).args([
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
    ]));
    assert_eq!(document["kinds"], json!(["tool_call"]));
    assert_eq!(
        document["entries"],
        json!([entry(
            "a5",
            "2026-01-01T09:00:05.000Z",
            json!([{"kind": "tool_call", "text": "read {\"path\":\"markertoolcall\"}"}])
        )])
    );
}

#[test]
fn show_exclude_without_kinds_preserves_other_claude_code_blocks() {
    let document = json_document(command(Path::new("fixtures/claude-code/projects")).args([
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
    ]));
    assert_eq!(
        document["entries"],
        json!([entry(
            "a09",
            "2026-01-01T09:00:09.000Z",
            json!([
                {"kind": "thinking", "text": "Quiet harbor thought."},
                {"kind": "tool_call", "text": "Bash {\"command\":\"ls\"}"}
            ])
        )])
    );
}

#[test]
fn selecting_every_kind_matches_the_default_and_all_names_its_selection() {
    let run = |options: &[&str]| {
        json_document(
            command(Path::new("fixtures/sessions"))
                .args([
                    "show",
                    "aaaaaaaa-0000-4000-8000-000000000001",
                    "--around",
                    "a5",
                ])
                .args(options),
        )
    };
    let default = run(&[]);
    assert_eq!(default["kinds"], json!(Kind::SHOWN));
    assert_eq!(run(&["--kinds", "all,error"]), default);
    assert_eq!(
        run(&[
            "--kinds",
            "error,custom_message,tool_result,tool_call,thinking,assistant,user",
        ]),
        default
    );
    let mut all = default;
    all["kinds"] = json!([
        "user",
        "assistant",
        "thinking",
        "tool_call",
        "tool_result",
        "custom_message"
    ]);
    assert_eq!(run(&["--kinds", "all"]), all);
}

#[test]
fn excluding_the_only_kind_in_a_nested_anchor_keeps_the_anchor_without_blocks() {
    let document = json_document(command(Path::new("fixtures/sessions")).args([
        "show",
        "aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f",
        "--around",
        "c1",
        "--exclude",
        "user",
    ]));
    assert_eq!(
        document["entries"],
        json!([entry("c1", "2026-01-03T09:00:01.000Z", json!([]))])
    );
}

#[test]
fn public_show_returns_the_complete_anchor_without_search_output() {
    let output = show(
        &Source {
            harness: rutter::harness::Harness::Pi,
            location: Location::Root(Path::new("fixtures/sessions").to_path_buf()),
        },
        "aaaaaaaa-0000-4000-8000-000000000001",
        "a5",
        0,
        0,
        &Kind::SHOWN,
        rutter::format::Format::Json,
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        json!({
            "schema_version": 1,
            "session_id": "aaaaaaaa-0000-4000-8000-000000000001",
            "anchor_id": "a5",
            "kinds": Kind::SHOWN,
            "entries": [entry("a5", "2026-01-01T09:00:05.000Z", json!([
                {"kind": "assistant", "text": "Shared orchard ＦＵＬＬＷＩＤＴＨ."},
                {"kind": "thinking", "text": "markerthinking"},
                {"kind": "tool_call", "text": "read {\"path\":\"markertoolcall\"}"}
            ]))],
            "fork": null
        })
    );
}

fn session(entries: &[Value]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("project")).unwrap();
    let lines = entries
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(root.path().join("project/time_session.jsonl"), lines).unwrap();
    root
}

fn command(root: &Path) -> Command {
    let mut command = crate::common::scrubbed_command();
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
    let search = json_document(command(root.path()).args(["search", "--keyword", "lighthouse"]));
    let hit = &search["hits"][0];
    let (session_id, entry_id) = (
        hit["session_id"].as_str().unwrap(),
        hit["entry_id"].as_str().unwrap(),
    );
    assert_eq!((session_id, entry_id), ("session", "anchor"));
    let shown = json_document(command(root.path()).args([
        "show", session_id, "--around", entry_id, "--before", "0", "--after", "0",
    ]));
    assert_eq!(shown["session_id"], "session");
    assert_eq!(shown["anchor_id"], "anchor");
    assert_eq!(
        shown["entries"],
        json!([entry(
            "anchor",
            "time",
            json!([{"kind": "assistant", "text": text}])
        )])
    );
    assert_eq!(std::fs::read(file).unwrap(), original);
}

#[test]
fn text_batch_labels_windows_and_separates_them_even_after_a_fork() {
    let root = session(&[
        json!({"type":"label", "id":"fork", "timestamp":"t0"}),
        json!({"type":"message", "id":"left", "parentId":"fork", "timestamp":"t1", "message":{"role":"user", "content":"left"}}),
        json!({"type":"message", "id":"right", "parentId":"fork", "timestamp":"t2", "message":{"role":"user", "content":"right"}}),
    ]);
    let output = command(root.path())
        .args([
            "show", "--at", "session", "fork", "--at", "session", "left", "--before", "0",
            "--after", "1",
        ])
        .assert()
        .success()
        .stderr("");
    let text = std::str::from_utf8(&output.get_output().stdout).unwrap();
    insta::assert_snapshot!(format!("{text}<end>"));
}

#[test]
fn a_single_window_can_read_more_than_twenty_entries_on_each_side() {
    let entries: Vec<_> = (0..=42u32)
        .map(|index| {
            json!({
                "type": "message",
                "id": index.to_string(),
                "parentId": index.checked_sub(1).map(|parent| parent.to_string()),
                "timestamp": "2026-01-01T09:00:00.000Z",
                "message": {"role": "user", "content": "text"}
            })
        })
        .collect();
    let root = session(&entries);
    let high = usize::MAX.to_string();
    let document = show_document(root.path(), "21", &["--before", &high, "--after", &high]);
    let ids = entry_ids(&document);
    assert_eq!(ids.len(), 43);
    assert_eq!(ids.first(), Some(&"0"));
    assert_eq!(ids.last(), Some(&"42"));
}

fn show_document(root: &Path, anchor: &str, options: &[&str]) -> Value {
    json_document(
        command(root)
            .args(["show", "session", "--around", anchor])
            .args(options),
    )
}

fn entry_ids(document: &Value) -> Vec<&str> {
    document["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap())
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
    let document = show_document(root.path(), "e6", &[]);
    assert_eq!(
        entry_ids(&document),
        [
            "e1", "e2", "e3", "e4", "e5", "e6", "e7", "e8", "e9", "e10", "e11"
        ]
    );
    for (entry, index) in document["entries"].as_array().unwrap().iter().zip(1..) {
        assert_eq!(
            entry["blocks"],
            json!([
                {"kind": "assistant", "text": format!("first {index}")},
                {"kind": "assistant", "text": format!("second {index}")}
            ])
        );
    }
    assert_eq!(document["anchor_id"], "e6");
    assert_eq!(document["entries"][5]["timestamp"], "time-7");
}

#[test]
fn custom_window_skips_metadata_but_keeps_an_empty_anchor() {
    let document = json_document(command(Path::new("fixtures/sessions")).args([
        "show",
        "aaaaaaaa-0000-4000-8000-000000000001",
        "--around",
        "a10",
        "--before",
        "2",
        "--after",
        "1",
    ]));
    assert_eq!(document["anchor_id"], "a10");
    assert_eq!(
        document["entries"],
        json!([
            entry("a6", "2026-01-01T09:00:06.000Z", json!([{"kind": "tool_result", "text": "markertoolresult"}])),
            entry("a9", "2026-01-01T09:00:09.000Z", json!([{"kind": "custom_message", "text": "markercustommessage"}])),
            entry("a10", "2026-01-01T09:00:10.000Z", json!([])),
            {
                "id": "a11",
                "timestamp": "2026-01-01T09:00:11.000Z",
                "boundary": {"kind": "compaction", "entry_id": "a1"},
                "blocks": []
            },
            {
                "id": "a12",
                "timestamp": "2026-01-01T09:00:12.000Z",
                "boundary": {"kind": "branch_summary", "entry_id": null},
                "blocks": []
            },
            entry("a13", "2026-01-02T09:00:03.000Z", json!([{"kind": "user", "text": "Twin harbor signal."}])),
        ])
    );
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
    let anchor_only = show_document(root.path(), "anchor", &["--before", "0", "--after", "0"]);
    assert_eq!(entry_ids(&anchor_only), ["anchor"]);
    assert_eq!(anchor_only["fork"], Value::Null);
    let completed = show_document(root.path(), "anchor", &["--before", "0", "--after", "1"]);
    assert_eq!(entry_ids(&completed), ["anchor", "next"]);
    assert_eq!(completed["fork"], Value::Null);
    let forked = show_document(root.path(), "anchor", &["--before", "0", "--after", "2"]);
    assert_eq!(
        forked["entries"],
        json!([
            entry(
                "anchor",
                "2026-01-01T09:00:00.000Z",
                json!([{"kind": "user", "text": "anchor"}])
            ),
            entry(
                "next",
                "2026-01-01T09:00:01.000Z",
                json!([{"kind": "assistant", "text": "next"}])
            ),
        ])
    );
    assert_eq!(
        forked["fork"],
        json!({"entry_id": "fork", "children": ["a", "z"]})
    );
}

#[test]
fn forward_traversal_reports_a_fork_even_if_only_one_child_has_a_selected_kind() {
    let root = session(&[
        json!({"type":"message","id":"anchor","timestamp":"t1","message":{"role":"user","content":"anchor"}}),
        json!({"type":"message","id":"fork","parentId":"anchor","timestamp":"t2","message":{"role":"toolResult","content":"unselected fork"}}),
        json!({"type":"message","id":"z","parentId":"fork","timestamp":"t3","message":{"role":"user","content":"never follow this branch"}}),
        json!({"type":"message","id":"a","parentId":"fork","timestamp":"t4","message":{"role":"toolResult","content":"unselected child"}}),
    ]);
    let document = show_document(
        root.path(),
        "anchor",
        &["--before", "0", "--after", "1", "--kinds", "user"],
    );
    assert_eq!(entry_ids(&document), ["anchor"]);
    assert_eq!(
        document["fork"],
        json!({"entry_id": "fork", "children": ["a", "z"]})
    );
}

#[test]
fn missing_session_and_anchor_errors_reach_stderr_without_partial_output() {
    let root = session(&[
        json!({"type":"message","id":"anchor","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}),
    ]);
    for (session_id, anchor_id) in [("missing-session", "anchor"), ("session", "missing-anchor")] {
        let result = show(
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
        );
        let error = result.unwrap_err();
        let named = match &error {
            Error::SessionNotFoundUnder {
                session_id: missing,
                path,
            } => session_id == "missing-session" && missing == session_id && path == root.path(),
            Error::EntryNotFound {
                session_id: session,
                entry_id,
            } => anchor_id == "missing-anchor" && session == session_id && entry_id == anchor_id,
            _ => false,
        };
        assert!(named, "{session_id} {anchor_id}: {error:?}");
        assert_runtime_error(command(root.path()).args([
            "show", session_id, "--around", anchor_id, "--before", "0", "--after", "0",
        ]));
    }
}

fn tools_show(anchor: &str, options: &[&str]) -> Value {
    json_document(
        command(Path::new("fixtures/tools/pi"))
            .args([
                "show",
                "aaaaaaaa-0000-4000-8000-000000000093",
                "--around",
                anchor,
            ])
            .args(options),
    )
}

#[test]
fn show_prints_a_failed_request_by_default_and_spends_the_count() {
    let document = tools_show("p10", &["--before", "1", "--after", "0"]);
    assert_eq!(document["anchor_id"], "p10");
    assert_eq!(
        document["entries"],
        json!([
            entry(
                "p09",
                "2026-01-03T09:00:09.000Z",
                json!([{"kind": "error", "text": "429 rate limit markerratelimit"}])
            ),
            entry(
                "p10",
                "2026-01-03T09:00:10.000Z",
                json!([{"kind": "user", "text": "Wait for the limit."}])
            ),
        ])
    );
    let narrowed = tools_show(
        "p10",
        &["--before", "1", "--after", "0", "--kinds", "user,assistant"],
    );
    assert_eq!(
        narrowed["entries"],
        json!([
            entry(
                "p07",
                "2026-01-03T09:00:07.000Z",
                json!([{"kind": "user", "text": "Try the tide table again."}])
            ),
            entry(
                "p10",
                "2026-01-03T09:00:10.000Z",
                json!([{"kind": "user", "text": "Wait for the limit."}])
            ),
        ])
    );
    assert_eq!(
        tools_show("p08", &["--before", "0", "--after", "0"])["entries"],
        json!([entry(
            "p08",
            "2026-01-03T09:00:08.000Z",
            json!([{"kind": "thinking", "text": "Read the tide table."}])
        )])
    );
    assert_eq!(
        tools_show("p06", &["--before", "0", "--after", "0"])["entries"],
        json!([entry(
            "p06",
            "2026-01-03T09:00:06.000Z",
            json!([{"kind": "tool_call", "text": "read {\"path\":\"tide-table.txt\"}"}])
        )])
    );
}

#[test]
fn show_names_a_selection_of_all_because_the_default_includes_error() {
    let default = tools_show("p09", &["--before", "0", "--after", "0"]);
    assert_eq!(default["kinds"], json!(Kind::SHOWN));
    let all = tools_show("p09", &["--before", "0", "--after", "0", "--kinds", "all"]);
    assert_eq!(
        all["kinds"],
        json!([
            "user",
            "assistant",
            "thinking",
            "tool_call",
            "tool_result",
            "custom_message"
        ])
    );
    assert_eq!(
        all["entries"],
        json!([entry("p09", "2026-01-03T09:00:09.000Z", json!([]))])
    );
}
