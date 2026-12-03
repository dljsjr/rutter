use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::{assert_usage_error, json_document};

fn fixture_search() -> Command {
    let mut command = common::scrubbed_command();
    command.args(["--root", "fixtures/sessions", "search"]);
    command
}

#[test]
fn regex_folds_unicode_case_unless_the_pattern_turns_it_off() {
    for (pattern, entries) in [
        ("orchard", vec!["b1", "a5"]),
        ("(?-i)orchard", vec!["a5"]),
        ("école", vec!["b6"]),
        ("(?-i)école", vec![]),
        ("(?-i)ÉCOLE", vec!["b6"]),
    ] {
        let report = json_document(fixture_search().args(["--regex", pattern]));
        assert_eq!(entry_ids(&report), entries, "{pattern}");
    }
}

#[test]
fn regex_matches_original_text_without_compatibility_normalization() {
    for (pattern, entries) in [("fullwidth", vec![]), ("ｆｕｌｌｗｉｄｔｈ", vec!["a5"])] {
        let report = json_document(fixture_search().args(["--regex", pattern]));
        assert_eq!(entry_ids(&report), entries, "{pattern}");
    }
}

fn entry_ids(report: &Value) -> Vec<&str> {
    report["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["entry_id"].as_str().unwrap())
        .collect()
}

fn pi_message(id: &str, timestamp: &str, content: Value) -> Value {
    json!({
        "type": "message", "id": id, "timestamp": timestamp,
        "message": { "role": "user", "content": content }
    })
}

fn write_pi_file(path: &std::path::Path, rows: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(path, text).unwrap();
}

fn with_session_dir(dir: &std::path::Path, pattern: &str) -> Command {
    let mut command = common::scrubbed_command();
    command
        .arg("--session-dir")
        .arg(dir)
        .args(["search", "--regex", pattern]);
    command
}

#[test]
fn regex_dot_matches_across_line_breaks_only_with_dotall() {
    let root = tempfile::tempdir().unwrap();
    write_pi_file(
        &root.path().join("sample.jsonl"),
        &[pi_message(
            "entry",
            "2026-01-01T00:00:00Z",
            json!("first\n\nsecond"),
        )],
    );
    for (pattern, entries) in [
        ("first.+second", vec![]),
        ("(?s)first.+second", vec!["entry"]),
    ] {
        let report = json_document(&mut with_session_dir(root.path(), pattern));
        assert_eq!(entry_ids(&report), entries, "{pattern}");
    }
}

#[test]
fn regex_snippet_uses_the_first_match_after_multibyte_text() {
    let root = tempfile::tempdir().unwrap();
    let text = format!("{}mark1{}mark2", "界".repeat(100), "z".repeat(200));
    write_pi_file(
        &root.path().join("sample.jsonl"),
        &[pi_message("entry", "2026-01-01T00:00:00Z", json!(text))],
    );
    let report = json_document(&mut with_session_dir(root.path(), r"mark\d"));
    assert_eq!(
        report["hits"][0]["snippet"],
        format!("…{}mark1{}…", "界".repeat(60), "z".repeat(95))
    );
}

#[test]
fn regex_repetition_matches_once_per_block_that_contains_an_x() {
    let root = tempfile::tempdir().unwrap();
    let timestamp = "2026-01-01T00:00:00Z";
    write_pi_file(
        &root.path().join("sample.jsonl"),
        &[
            pi_message("letters", timestamp, json!("aaaX aaaa xxx")),
            pi_message("without", timestamp, json!("aaaa")),
        ],
    );
    let report = json_document(&mut with_session_dir(root.path(), "x+"));
    assert_eq!(entry_ids(&report), ["letters"]);
    assert_eq!(report["total"], 1);
}

#[test]
fn regex_orders_by_timestamp_then_session_entry_file_and_block_and_limits_hits() {
    let root = tempfile::tempdir().unwrap();
    let tied = "2026-01-02T00:00:00Z";
    write_pi_file(
        &root.path().join("first/z.jsonl"),
        &[
            pi_message("a", tied, json!("needle session z")),
            pi_message("old", "2026-01-01T00:00:00Z", json!("needle needle needle")),
        ],
    );
    write_pi_file(
        &root.path().join("second/m.jsonl"),
        &[
            pi_message("z", tied, json!("needle entry z")),
            pi_message(
                "a",
                tied,
                json!([
                    {"type":"text", "text":"needle first block"},
                    {"type":"text", "text":"needle second block"}
                ]),
            ),
        ],
    );
    write_pi_file(
        &root.path().join("third/m.jsonl"),
        &[
            pi_message("a", tied, json!("needle later file")),
            pi_message(
                "new",
                "2026-01-03T00:00:00Z",
                json!("needle in a much longer block than the other matches"),
            ),
        ],
    );
    let ordered = [
        "needle in a much longer block than the other matches",
        "needle first block",
        "needle second block",
        "needle later file",
        "needle entry z",
        "needle session z",
        "needle needle needle",
    ];
    for limit in ["4", "20"] {
        let report = json_document(
            common::scrubbed_command()
                .arg("--root")
                .arg(root.path())
                .args(["search", "--regex", "needle", "--limit", limit]),
        );
        let snippets: Vec<_> = report["hits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|hit| hit["snippet"].as_str().unwrap())
            .collect();
        let shown = limit.parse::<usize>().unwrap().min(ordered.len());
        assert_eq!(report["total"], ordered.len());
        assert_eq!(snippets, ordered[..shown]);
    }
}

#[test]
fn regex_counts_matching_blocks_in_each_unsearched_kind() {
    let report = json_document(fixture_search().args([
        "--regex",
        "harb[ou]r",
        "--kinds",
        "all",
        "--exclude",
        "thinking,tool_call,tool_result,custom_message",
    ]));
    assert_eq!(report["total"], 3);
    assert_eq!(report["searched"], json!(["user", "assistant"]));
    assert_eq!(
        report["not_searched"],
        json!([
            {"kind":"thinking", "count":1},
            {"kind":"tool_call", "count":1},
            {"kind":"tool_result", "count":1},
            {"kind":"custom_message", "count":1}
        ])
    );
}

#[test]
fn regex_time_range_is_inclusive_at_since_and_exclusive_at_until_for_both_counts() {
    let report = json_document(fixture_search().args([
        "--regex",
        "garden|harb[ou]r",
        "--exclude",
        "user",
        "--since",
        "2026-01-02T09:00:03Z",
        "--until",
        "2026-01-02T09:00:07Z",
    ]));
    assert_eq!(entry_ids(&report), ["b5"]);
    assert_eq!(
        report["not_searched"],
        json!([
            {"kind":"user", "count":2},
            {"kind":"thinking", "count":0},
            {"kind":"tool_call", "count":0},
            {"kind":"tool_result", "count":0},
            {"kind":"custom_message", "count":0}
        ])
    );
}

#[test]
fn regex_honors_project_and_nested_filters_for_both_harnesses() {
    for (harness, root, entries) in [
        ("pi", "fixtures/sessions", vec!["c1"]),
        (
            "claude-code",
            "fixtures/claude-code/projects",
            vec!["s02", "s01"],
        ),
    ] {
        for (project, nested) in [
            ("/Users/me/proj-a", false),
            ("/Users/me/proj-b", true),
            ("/Users/me/proj-a", true),
        ] {
            let mut command = common::scrubbed_command();
            command.args([
                "--harness",
                harness,
                "--root",
                root,
                "search",
                "--regex",
                "marker(subagent|oldsubagent)",
                "--project",
                project,
            ]);
            if nested {
                command.arg("--nested");
            }
            let report = json_document(&mut command);
            let expected = if nested && project == "/Users/me/proj-a" {
                entries.as_slice()
            } else {
                &[]
            };
            assert_eq!(
                entry_ids(&report),
                expected,
                "{harness} {project} nested={nested}"
            );
            assert_eq!(report["scope"]["harness"], harness);
            assert_eq!(report["scope"]["project"], project);
            assert_eq!(report["scope"]["nested"], nested);
        }
    }
}

fn toon_document(command: &mut Command) -> Value {
    let output = command.arg("--format=toon").assert().success().stderr("");
    let text = std::str::from_utf8(&output.get_output().stdout).unwrap();
    toon_format::decode_default(text).unwrap()
}

#[test]
fn regex_hits_have_no_score_and_json_and_toon_keep_a_null_score_key() {
    let command = || {
        let mut command = fixture_search();
        command.args(["--regex", "twin harb[ou]r", "--limit", "1"]);
        command
    };
    let json = json_document(&mut command());
    let toon = toon_document(&mut command());
    assert_eq!(toon, json);
    assert_eq!(
        json,
        json!({
            "schema_version": 1,
            "hits": [{
                "session_id": "aaaaaaaa-0000-4000-8000-000000000001",
                "entry_id": "a13",
                "timestamp": "2026-01-02T09:00:03.000Z",
                "kind": "user",
                "score": null,
                "snippet": "Twin harbor signal."
            }],
            "total": 2,
            "searched": ["user", "assistant"],
            "not_searched": [
                {"kind":"thinking", "count":0},
                {"kind":"tool_call", "count":0},
                {"kind":"tool_result", "count":0},
                {"kind":"custom_message", "count":0}
            ],
            "scope": {
                "sessions": 2, "harness": "pi", "project": null, "exclude_projects": [],
                "session": null, "since": null, "until": null, "nested": false,
                "active_excluded": false
            }
        })
    );
}

#[test]
fn a_regex_that_can_never_match_is_allowed() {
    let report = json_document(fixture_search().args(["--regex", "[a&&b]"]));
    assert!(entry_ids(&report).is_empty());
    assert_eq!(report["total"], 0);
}

#[test]
fn regex_rejects_patterns_that_can_match_empty_text() {
    for pattern in ["^", "x*", "(?:|x)", ""] {
        assert!(rutter::query::parse_regex(pattern).is_err(), "{pattern}");
        assert_usage_error(fixture_search().args(["--regex", pattern]));
    }
}
