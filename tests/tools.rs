use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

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

fn report(command: &mut Command) -> Value {
    let output = command.arg("--format=json").assert().success().stderr("");
    serde_json::from_slice(&output.get_output().stdout).unwrap()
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
                call["tool"],
                call["outcome"],
                call["result_entry_id"]
            ])
        })
        .collect();
    assert_eq!(
        coordinates,
        [
            json!(["p06", "read", "none", null]),
            json!(["p02", "bash", "error", "p04"]),
            json!(["p02", "read", "ok", "p03"]),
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
                call["tool"],
                call["outcome"],
                call["result_entry_id"],
                call["output"]
            ])
        })
        .collect();
    assert_eq!(
        rows,
        [
            json!(["c10", "Read", "none", null, null]),
            json!(["c07", "Read", "none", null, null]),
            json!(["c05", "Bash", "ok", "c06", "error log is empty"]),
            json!([
                "c02",
                "Bash",
                "error",
                "c03",
                "The tool call was interrupted before a result was received."
            ]),
            json!([
                "c02",
                "Read",
                "ok",
                "c03",
                "Station log: the platform is open."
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
fn text_filters_quote_the_matching_result_block_and_do_not_pool_terms() {
    for (flag, query) in [
        ("--keyword", "ｍａｐｌｅ JUNCTION"),
        ("--regex", "(?-i)Maple Junction"),
    ] {
        let report = report(tools("claude-code").args([flag, query]));
        assert_eq!(report["total"], 1);
        assert_eq!(report["calls"][0]["tool"], "Read");
        assert_eq!(report["calls"][0]["result_entry_id"], "c03");
        assert_eq!(
            report["calls"][0]["output"],
            "The next train stops at Maple Junction."
        );
    }
    for query in ["platform Maple", "file_path Maple"] {
        assert_eq!(
            report(tools("claude-code").args(["--keyword", query]))["total"],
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
    for (flag, query) in [
        ("--keyword", "error log is empty"),
        ("--regex", "^error log is empty$"),
    ] {
        let result = report(tools("claude-code").args([flag, query]));
        assert_eq!(result["total"], 1);
        assert_eq!(result["calls"][0]["result_entry_id"], "c06");
        assert_eq!(result["calls"][0]["outcome"], "ok");
        assert_eq!(
            report(tools("claude-code").args(["--errors", flag, query]))["total"],
            0
        );
    }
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
        (&[][..], "first", "first output"),
        (&["--keyword", "failure"][..], "later", "failure output"),
    ] {
        let report = run(options);
        assert_eq!(report["total"], 1);
        let call = &report["calls"][0];
        assert_eq!(call["outcome"], "error");
        assert_eq!(call["result_entry_id"], entry);
        assert_eq!(call["output"], output);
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
fn argument_snippets_do_not_include_the_tool_name_and_center_on_the_first_match() {
    let directory = tempfile::tempdir().unwrap();
    let path = format!("{}mark1{}mark2", "界".repeat(170), "x".repeat(180));
    write_rows(
        directory.path(),
        "sample.jsonl",
        &[pi_call(
            "entry",
            json!([
                {"type":"toolCall", "id":"call", "name":"RéAd", "arguments":{"path": path}}
            ]),
        )],
    );
    let run = |args: &[&str]| {
        report(
            common::scrubbed_command()
                .arg("--session-dir")
                .arg(directory.path())
                .args(["tools", "--tool", "r?ad"])
                .args(args),
        )
    };
    assert_eq!(
        run(&[])["calls"][0]["arguments"],
        format!("{{\"path\":\"{}…", "界".repeat(151))
    );
    let expected = format!("…{}mark1{}…", "界".repeat(60), "x".repeat(95));
    for args in [["--keyword", "ＭＡＲＫ１"], ["--regex", r"mark\d"]] {
        assert_eq!(run(&args)["calls"][0]["arguments"], expected);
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
