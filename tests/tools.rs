use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::json_document as report;

fn tools(harness: &str) -> Command {
    let mut command = common::scrubbed_command();
    command.args([
        "--harness",
        harness,
        "--root",
        &format!("fixtures/tools/{harness}"),
        "tools",
    ]);
    command
}

#[test]
fn pi_joins_calls_to_their_own_results_and_ignores_orphans() {
    let report = report(&mut tools("pi"));
    assert_eq!(report["total"], 3);
    let calls = report["calls"].as_array().unwrap();
    let coordinates: Vec<_> = calls
        .iter()
        .map(|call| {
            json!([
                call["entry_id"],
                call["call_id"],
                call["tool"],
                call["outcome"],
                call["result_entry_id"]
            ])
        })
        .collect();
    assert_eq!(
        coordinates,
        [
            json!(["p06", "toolu_pi_pending", "read", "none", null]),
            json!(["p02", "toolu_pi_bash", "bash", "error", "p04"]),
            json!(["p02", "toolu_pi_read", "read", "ok", "p03"]),
        ]
    );
}

#[test]
fn claude_code_keeps_results_in_the_same_entry_separate_by_call_id() {
    let report = report(&mut tools("claude-code"));
    assert_eq!(report["total"], 5);
    let rows: Vec<_> = report["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| {
            json!([
                call["entry_id"],
                call["call_id"],
                call["tool"],
                call["outcome"],
                call["result_entry_id"],
                call["result"]
            ])
        })
        .collect();
    assert_eq!(
        rows,
        [
            json!(["c10", "toolu_cc_pending", "Read", "none", null, null]),
            json!(["c07", "toolu_cc_image", "Read", "none", null, null]),
            json!([
                "c05",
                "toolu_cc_false",
                "Bash",
                "ok",
                "c06",
                "error log is empty"
            ]),
            json!([
                "c02",
                "toolu_cc_bash",
                "Bash",
                "error",
                "c03",
                "The tool call was interrupted before a result was received."
            ]),
            json!([
                "c02",
                "toolu_cc_read",
                "Read",
                "ok",
                "c03",
                "Station log: the platform is open. The next train stops at Maple Junction."
            ]),
        ]
    );
}

#[test]
fn time_bounds_select_calls_but_do_not_exclude_their_later_results() {
    for (harness, session, since, until, call, results) in [
        (
            "pi",
            "aaaaaaaa-0000-4000-8000-000000000093",
            "2026-01-03T09:00:02Z",
            "2026-01-03T09:00:03Z",
            "p02",
            ["p04", "p03"],
        ),
        (
            "claude-code",
            "11111111-0000-4000-8000-000000000093",
            "2026-01-04T09:00:02Z",
            "2026-01-04T09:00:03Z",
            "c02",
            ["c03", "c03"],
        ),
    ] {
        let report =
            report(tools(harness).args(["--session", session, "--since", since, "--until", until]));
        assert_eq!(report["total"], 2);
        for (index, (result, outcome)) in results.into_iter().zip(["error", "ok"]).enumerate() {
            let row = &report["calls"][index];
            assert_eq!(row["entry_id"], call);
            assert_eq!(row["result_entry_id"], result);
            assert_eq!(row["outcome"], outcome);
        }
        assert_eq!(report["scope"]["session"], session);
        assert_eq!(report["scope"]["until"], until.replace('Z', ".000Z"));
    }
}

#[test]
fn project_and_since_filters_keep_only_the_newer_calls_in_the_selected_project() {
    for (harness, since, entries) in [
        ("pi", "2026-01-03T10:00:05+01:00", &["p06"][..]),
        (
            "claude-code",
            "2026-01-04T10:00:05+01:00",
            &["c10", "c07", "c05"][..],
        ),
    ] {
        let report =
            report(tools(harness).args(["--project", "/Users/me/proj-tools", "--since", since]));
        let ids: Vec<_> = report["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["entry_id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, entries);
        assert_eq!(report["scope"]["project"], "/Users/me/proj-tools");
        assert_eq!(
            report["scope"]["since"],
            since.replace("T10:00:05+01:00", "T09:00:05.000Z")
        );
        assert_eq!(report["scope"]["sessions"], 1);
    }
}

#[test]
fn call_and_result_filters_match_only_their_own_text_and_both_must_hold() {
    for (harness, read, result, call_entries, result_entry, pending_arg) in [
        (
            "pi",
            "read",
            "Harbor log",
            &["p06", "p02"][..],
            "p02",
            "tide-table",
        ),
        (
            "claude-code",
            "Read",
            "Maple Junction",
            &["c10", "c07", "c02"][..],
            "c02",
            "fare-table",
        ),
    ] {
        let run = |args: &[&str]| {
            let report = report(tools(harness).args(args));
            let calls = report["calls"].as_array().unwrap();
            assert_eq!(report["total"], calls.len());
            calls
                .iter()
                .map(|call| json!([call["entry_id"], call["tool"]]))
                .collect::<Vec<_>>()
        };
        let matched = [json!([result_entry, read])];
        let expected_calls: Vec<_> = call_entries
            .iter()
            .map(|entry| json!([entry, read]))
            .collect();
        let upper = result.to_uppercase();
        assert_eq!(run(&["--call", "^rEaD "]), expected_calls);
        assert_eq!(run(&["--result", &upper]), matched);
        assert_eq!(run(&["--call", "^rEaD ", "--result", result]), matched);
        assert_eq!(run(&["--call", &format!("(?-i)^{read} ")]), expected_calls);
        assert!(run(&["--call", "(?-i)^rEaD "]).is_empty());
        assert_eq!(run(&["--result", &format!("(?-i){result}")]), matched);
        assert!(run(&["--result", &format!("(?-i){upper}")]).is_empty());
        assert!(run(&["--call", "^bash ", "--result", result]).is_empty());
        assert!(run(&["--tool", "bash", "--call", "^rEaD ", "--result", result]).is_empty());
        assert!(run(&["--call", result]).is_empty());
        assert_eq!(
            run(&["--call", pending_arg]),
            [json!([call_entries[0], read])]
        );
        assert!(run(&["--call", &format!("^{pending_arg}")]).is_empty());
        assert!(run(&["--result", pending_arg]).is_empty());
        assert!(run(&["--call", pending_arg, "--result", ".+"]).is_empty());
    }
}

#[test]
fn result_filter_quotes_the_first_matching_block_and_does_not_join_blocks() {
    for (regex, expected) in [
        (
            "(?-i)Maple Junction",
            "The next train stops at Maple Junction.",
        ),
        (
            "Maple Junction|platform",
            "Station log: the platform is open.",
        ),
    ] {
        let report = report(tools("claude-code").args(["--result", regex]));
        assert_eq!(report["total"], 1);
        assert_eq!(report["calls"][0]["tool"], "Read");
        assert_eq!(report["calls"][0]["result_entry_id"], "c03");
        assert_eq!(report["calls"][0]["result"], expected);
    }
    for regex in ["(?s)platform.*Maple", "(?s)file_path.*Maple"] {
        assert_eq!(
            report(tools("claude-code").args(["--result", regex]))["total"],
            0
        );
    }
}

#[test]
fn nested_failures_are_newest_first_and_counted_even_when_limited() {
    for (harness, tool, parent, nested) in [
        ("pi", "bash", "p02", "pn02"),
        ("claude-code", "Bash", "c02", "cn02"),
    ] {
        for (options, expected, total, sessions) in [
            (vec![], vec![parent], 1, 1),
            (vec!["--nested"], vec![nested, parent], 2, 2),
            (vec!["--nested", "--limit", "1"], vec![nested], 2, 2),
        ] {
            let report = report(tools(harness).arg("--errors").args(options));
            let ids: Vec<_> = report["calls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| row["entry_id"].as_str().unwrap())
                .collect();
            assert_eq!(ids, expected, "{harness}");
            assert_eq!(report["total"], total);
            assert_eq!(report["scope"]["sessions"], sessions);
            assert_eq!(report["scope"]["nested"], sessions == 2);
            assert_eq!(report["by_tool"], json!([{"tool": tool, "count": total}]));
        }
    }
}

#[test]
fn the_active_session_is_excluded_unless_named_or_included() {
    for (harness, variable, session, total) in [
        (
            "pi",
            "PI_SESSION_ID",
            "aaaaaaaa-0000-4000-8000-000000000093",
            3,
        ),
        (
            "claude-code",
            "CLAUDE_CODE_SESSION_ID",
            "11111111-0000-4000-8000-000000000093",
            5,
        ),
    ] {
        let run = |args: &[&str]| report(tools(harness).env(variable, session).args(args));
        let excluded = run(&["--nested"]);
        assert_eq!(excluded["total"], 0);
        assert_eq!(excluded["scope"]["sessions"], 0);
        assert_eq!(excluded["scope"]["active_excluded"], true);
        for args in [&["--session", session][..], &["--include-active"][..]] {
            let included = run(args);
            assert_eq!(included["total"], total);
            assert_eq!(included["scope"]["sessions"], 1);
            assert_eq!(included["scope"]["active_excluded"], false);
        }
    }
}

#[test]
fn a_successful_result_with_error_text_does_not_pass_errors() {
    let args = [
        "--tool",
        "bash",
        "--call",
        "^bash ",
        "--result",
        "^error log is empty$",
    ];
    let result = report(tools("claude-code").args(args));
    assert_eq!(result["total"], 1);
    assert_eq!(result["calls"][0]["result_entry_id"], "c06");
    assert_eq!(result["calls"][0]["outcome"], "ok");
    assert_eq!(
        report(tools("claude-code").arg("--errors").args(args))["total"],
        0
    );
}

fn write_rows(root: &std::path::Path, file: &str, rows: &[Value]) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(path, text).unwrap();
}

fn pi_call(id: &str, content: Value) -> Value {
    json!({"type": "message", "id": id, "timestamp": "2026-01-03T09:00:02.000Z",
        "message": {"role": "assistant", "content": content}})
}

#[test]
fn tied_calls_sort_by_session_entry_and_block_and_tied_tool_counts_sort_by_name() {
    let root = tempfile::tempdir().unwrap();
    write_rows(
        root.path(),
        "a/z.jsonl",
        &[pi_call(
            "a",
            json!([
                {"type":"toolCall", "id":"a1", "name":"Bash"}
            ]),
        )],
    );
    write_rows(
        root.path(),
        "z/a.jsonl",
        &[
            pi_call("z", json!([{"type":"toolCall", "id":"z1", "name":"Read"}])),
            pi_call(
                "a",
                json!([
                    {"type":"toolCall", "id":"z2", "name":"Read"},
                    {"type":"toolCall", "id":"z3", "name":"Bash"},
                ]),
            ),
        ],
    );
    let report = report(
        common::scrubbed_command()
            .arg("--root")
            .arg(root.path())
            .args(["tools", "--limit", "3"]),
    );
    let coordinates: Vec<_> = report["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| {
            json!([
                call["session_id"],
                call["entry_id"],
                call["tool"],
                call["arguments"]
            ])
        })
        .collect();
    assert_eq!(
        coordinates,
        [
            json!(["a", "a", "Read", ""]),
            json!(["a", "a", "Bash", ""]),
            json!(["a", "z", "Read", ""])
        ]
    );
    assert_eq!(report["total"], 4);
    assert_eq!(
        report["by_tool"],
        json!([{"tool":"Bash", "count":2}, {"tool":"Read", "count":2}])
    );
}

#[test]
fn a_later_error_makes_the_call_fail_even_when_an_earlier_block_is_quoted() {
    let directory = tempfile::tempdir().unwrap();
    let result = |id, error, text| {
        json!({
            "type":"message", "id":id, "timestamp":"2026-01-03T09:00:03.000Z",
            "message":{"role":"toolResult", "toolCallId":"call", "isError":error, "content":text}
        })
    };
    write_rows(
        directory.path(),
        "sample.jsonl",
        &[
            pi_call(
                "entry",
                json!([{"type":"toolCall", "id":"call", "name":"bash"}]),
            ),
            result("first", false, "first output"),
            result("later", true, "failure output"),
        ],
    );
    let run = |args: &[&str]| {
        report(
            common::scrubbed_command()
                .arg("--session-dir")
                .arg(directory.path())
                .args(["tools", "--errors"])
                .args(args),
        )
    };
    for (options, entry, output) in [
        (&[][..], "first", "first output failure output"),
        (&["--result", "failure"][..], "later", "failure output"),
        (
            &["--result", "failure", "--full"][..],
            "first",
            "first output\n\nfailure output",
        ),
    ] {
        let report = run(options);
        assert_eq!(report["total"], 1);
        let call = &report["calls"][0];
        assert_eq!(call["outcome"], "error");
        assert_eq!(call["result_entry_id"], entry);
        assert_eq!(call["result"], output);
    }
}

#[test]
fn a_result_in_another_file_does_not_answer_a_call() {
    let directory = tempfile::tempdir().unwrap();
    write_rows(
        directory.path(),
        "call.jsonl",
        &[pi_call(
            "entry",
            json!([
                {"type":"toolCall", "id":"one", "name":"bash"}
            ]),
        )],
    );
    write_rows(
        directory.path(),
        "result.jsonl",
        &[json!({
            "type":"message", "id":"result", "timestamp":"2026-01-03T09:00:03.000Z",
            "message":{"role":"toolResult", "toolCallId":"one", "isError":true, "content":"in another file"}
        })],
    );
    let report = report(
        common::scrubbed_command()
            .arg("--session-dir")
            .arg(directory.path())
            .arg("tools"),
    );
    assert_eq!(report["scope"]["sessions"], 2);
    assert_eq!(report["total"], 1);
    assert_eq!(report["calls"][0]["outcome"], "none");
    assert_eq!(report["calls"][0]["result_entry_id"], Value::Null);
}

#[test]
fn argument_snippets_center_on_the_first_match_and_full_keeps_all_arguments() {
    let path = format!("{}mark1{}mark2   more", "界".repeat(170), "x".repeat(180));
    for (harness, key, row) in [
        (
            "pi",
            "path",
            pi_call(
                "entry",
                json!([
                    {"type":"toolCall", "id":"call", "name":"RéAd", "arguments":{"path": path}}
                ]),
            ),
        ),
        (
            "claude-code",
            "file_path",
            json!({
                "type":"assistant", "uuid":"entry", "parentUuid":null,
                "timestamp":"2026-01-03T09:00:02.000Z", "message":{
                    "id":"msg_entry", "role":"assistant", "content":[
                        {"type":"tool_use", "id":"call", "name":"RéAd", "input":{"file_path":path}}
                    ], "stop_reason":"tool_use"
                }
            }),
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        write_rows(directory.path(), "sample.jsonl", &[row]);
        let command = || {
            let mut command = common::scrubbed_command();
            command
                .args(["--harness", harness, "--session-dir"])
                .arg(directory.path())
                .args(["tools", "--tool", "r?ad"]);
            command
        };
        let run = |args: &[&str]| report(command().args(args))["calls"][0]["arguments"].clone();
        let prefix = format!("{{\"{key}\":\"");
        assert_eq!(
            run(&[]),
            format!("{prefix}{}…", "界".repeat(160 - prefix.len()))
        );
        let expected = format!("…{}mark1{}…", "界".repeat(60), "x".repeat(95));
        for pattern in ["MARK1", r"mark\d"] {
            assert_eq!(run(&["--call", pattern]), expected);
        }
        assert_eq!(
            run(&["--call", r"mark\d", "--full"]),
            format!("{prefix}{path}\"}}")
        );
    }
}

#[test]
fn tool_patterns_match_the_whole_name_with_wildcards_and_ignore_case() {
    for (harness, name, total) in [("pi", "bash", 1), ("claude-code", "Bash", 2)] {
        for pattern in ["bash", "BA?H", "b*h", "*ASH", "bAsH*"] {
            let report = report(tools(harness).args(["--tool", pattern]));
            assert_eq!(report["total"], total, "{harness}: {pattern}");
            assert!(
                report["calls"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|call| call["tool"] == name)
            );
        }
        for pattern in ["ash", "ba??h", "b.sh", "b[as]h"] {
            assert_eq!(
                report(tools(harness).args(["--tool", pattern]))["total"],
                0,
                "{harness}: {pattern}"
            );
        }
    }
}

#[test]
fn a_tool_pattern_too_large_to_compile_is_a_usage_error_that_names_the_pattern() {
    let pattern = "?".repeat(50_000);
    let error = rutter::tools::ToolPattern::parse(&pattern).unwrap_err();
    assert!(
        matches!(
            &error,
            rutter::error::UsageError::InvalidToolPattern {
                pattern: given,
                source: regex::Error::CompiledTooBig(_),
            } if *given == pattern
        ),
        "{error:?}"
    );
    common::assert_usage_error(common::scrubbed_command().args([
        "--root",
        "fixtures/tools/pi",
        "tools",
        "--tool",
        &pattern,
    ]));
}
