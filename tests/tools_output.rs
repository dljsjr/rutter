use assert_cmd::Command;
use rutter::harness::Harness;
use rutter::output::ScopeLine;
use rutter::tools_output::{CallRow, Outcome, Report, ToolCount, render};
use serde_json::{Value, json};

mod common;

use common::json_document;

const SESSION: &str = "aaaaaaaa-0000-4000-8000-000000000093";
const BASH_ARGUMENTS: &str = r#"{"command":"grep -f bearings.txt chart.txt"}"#;
const BASH_RESULT_BODY: &str = "Chart check began at the east light. The route crossed the harbor, turned past the old tower, and reached the channel. The bearing list was stale. The south light was still on, but the last buoy had drifted beyond the edge of the printed chart. Inspect the next tide table before departure.";

// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

fn scope(sessions: usize, harness: Harness, nested: bool) -> ScopeLine {
    ScopeLine {
        sessions,
        harness,
        project: None,
        exclude_projects: vec![],
        session: None,
        since: None,
        until: None,
        nested,
        active_excluded: false,
    }
}

fn pi_scope() -> ScopeLine {
    scope(1, Harness::Pi, false)
}

fn nested_scope() -> ScopeLine {
    scope(2, Harness::Pi, true)
}

fn by_tool(counts: &[(&str, usize)]) -> Vec<ToolCount> {
    counts
        .iter()
        .map(|(tool, count)| ToolCount {
            tool: (*tool).to_owned(),
            count: *count,
        })
        .collect()
}

fn report(calls: Vec<CallRow>, total: usize, counts: &[(&str, usize)], scope: ScopeLine) -> Report {
    Report {
        calls,
        total,
        by_tool: by_tool(counts),
        scope,
    }
}

fn pending_read() -> CallRow {
    CallRow {
        session_id: SESSION.into(),
        entry_id: "p06".into(),
        call_id: "toolu_pi_pending".into(),
        timestamp: "2026-01-03T09:00:06.000Z".into(),
        tool: "read".into(),
        outcome: Outcome::None,
        result_entry_id: None,
        arguments: r#"{"path":"tide-table.txt"}"#.into(),
        result: None,
    }
}

fn failed_bash(result: &str) -> CallRow {
    CallRow {
        session_id: SESSION.into(),
        entry_id: "p02".into(),
        call_id: "toolu_pi_bash".into(),
        timestamp: "2026-01-03T09:00:02.000Z".into(),
        tool: "bash".into(),
        outcome: Outcome::Error,
        result_entry_id: Some("p04".into()),
        arguments: BASH_ARGUMENTS.into(),
        result: Some(result.into()),
    }
}

fn failed_bash_snippet() -> CallRow {
    failed_bash(concat!(
        "Chart check began at the east light. The route crossed the harbor, turned past t",
        "…",
        " chart. Inspect the next tide table before departure. Command exited with code 2",
    ))
}

fn successful_read() -> CallRow {
    CallRow {
        session_id: SESSION.into(),
        entry_id: "p02".into(),
        call_id: "toolu_pi_read".into(),
        timestamp: "2026-01-03T09:00:02.000Z".into(),
        tool: "read".into(),
        outcome: Outcome::Ok,
        result_entry_id: Some("p03".into()),
        arguments: r#"{"path":"harbor.txt"}"#.into(),
        result: Some("Harbor log: the east light is green.".into()),
    }
}

fn nested_bash() -> CallRow {
    CallRow {
        session_id: format!("{SESSION}/subagents/worker-93a1b2c3d4e5"),
        entry_id: "pn02".into(),
        call_id: "toolu_pi_nested".into(),
        timestamp: "2026-01-03T09:00:32.000Z".into(),
        tool: "bash".into(),
        outcome: Outcome::Error,
        result_entry_id: Some("pn03".into()),
        arguments: r#"{"command":"ls light-schedule.txt"}"#.into(),
        result: Some(
            "ls: light-schedule.txt: No such file or directory Command exited with code 1".into(),
        ),
    }
}

#[test]
fn no_calls_print_only_the_count_and_the_scope() {
    let empty = report(vec![], 0, &[], pi_scope());
    insta::assert_snapshot!("no_calls", marked_end(render(&empty, false, false)));
    insta::assert_snapshot!("no_failed_calls", marked_end(render(&empty, true, false)));
}

#[test]
fn one_call_prints_its_row_the_singular_count_and_the_tool_counts() {
    let one = report(vec![failed_bash_snippet()], 1, &[("bash", 1)], pi_scope());
    insta::assert_snapshot!("one_call", marked_end(render(&one, false, false)));
    insta::assert_snapshot!("one_failed_call", marked_end(render(&one, true, false)));
}

#[test]
fn several_calls_are_numbered_with_a_blank_line_after_each_and_a_missing_result_says_so() {
    let several = report(
        vec![pending_read(), failed_bash_snippet(), successful_read()],
        3,
        &[("read", 2), ("bash", 1)],
        pi_scope(),
    );
    insta::assert_snapshot!("several_calls", marked_end(render(&several, false, false)));
    let failed = report(
        vec![nested_bash(), failed_bash_snippet()],
        2,
        &[("bash", 2)],
        nested_scope(),
    );
    insta::assert_snapshot!(
        "several_failed_calls",
        marked_end(render(&failed, true, false))
    );
}

#[test]
fn fewer_rows_than_calls_print_the_limited_count() {
    let limited = report(
        vec![pending_read()],
        3,
        &[("read", 2), ("bash", 1)],
        pi_scope(),
    );
    insta::assert_snapshot!("limited_calls", marked_end(render(&limited, false, false)));
    let failed = report(vec![nested_bash()], 2, &[("bash", 2)], nested_scope());
    insta::assert_snapshot!(
        "limited_failed_calls",
        marked_end(render(&failed, true, false))
    );
}

#[test]
fn an_empty_tool_name_is_quoted_in_the_row_and_the_tool_counts() {
    let call = CallRow {
        session_id: "sample".into(),
        entry_id: "call".into(),
        call_id: "tool1".into(),
        timestamp: "2026-01-03T09:00:02.000Z".into(),
        tool: String::new(),
        outcome: Outcome::Error,
        result_entry_id: Some("result".into()),
        arguments: "{}".into(),
        result: Some("Tool not found".into()),
    };
    insta::assert_snapshot!(marked_end(render(
        &report(vec![call], 1, &[("", 1)], pi_scope()),
        false,
        false
    )));
}

#[test]
fn full_indents_each_line_of_the_result_and_leaves_blank_lines_empty() {
    let call = failed_bash(&format!(
        "{BASH_RESULT_BODY}\n\n\nCommand exited with code 2"
    ));
    insta::assert_snapshot!(marked_end(render(
        &report(vec![call], 1, &[("bash", 1)], pi_scope()),
        true,
        true
    )));
}

#[test]
fn full_prints_no_result_for_a_call_without_one() {
    insta::assert_snapshot!(marked_end(render(
        &report(
            vec![pending_read()],
            3,
            &[("read", 2), ("bash", 1)],
            pi_scope()
        ),
        false,
        true
    )));
}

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

fn toon_document(command: &mut Command) -> Value {
    let output = command
        .args(["--format", "toon"])
        .assert()
        .success()
        .stderr("");
    toon_format::decode_default(std::str::from_utf8(&output.get_output().stdout).unwrap()).unwrap()
}

fn rows(document: &Value) -> Vec<Value> {
    document["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| json!([call["entry_id"], call["tool"], call["outcome"]]))
        .collect()
}

#[test]
fn documents_keep_an_empty_tool_name_empty() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("sample.jsonl"), concat!(
        "{\"type\":\"message\",\"id\":\"call\",\"timestamp\":\"2026-01-03T09:00:02.000Z\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"toolCall\",\"id\":\"tool1\",\"name\":\"\",\"arguments\":{}}]}}\n",
        "{\"type\":\"message\",\"id\":\"result\",\"timestamp\":\"2026-01-03T09:00:03.000Z\",\"message\":{\"role\":\"toolResult\",\"toolCallId\":\"tool1\",\"toolName\":\"\",\"isError\":true,\"content\":\"Tool not found\"}}\n",
    )).unwrap();
    let command = || {
        let mut command = common::scrubbed_command();
        command
            .arg("--session-dir")
            .arg(directory.path())
            .arg("tools");
        command
    };
    for document in [json_document(&mut command()), toon_document(&mut command())] {
        assert_eq!(document["calls"][0]["tool"], "");
        assert_eq!(document["by_tool"][0]["tool"], "");
    }
}

#[test]
fn unmatched_result_joins_its_first_and_last_eighty_collapsed_characters() {
    let report = json_document(&mut tools("pi"));
    let result = report["calls"][1]["result"].as_str().unwrap();
    assert_eq!(result, failed_bash_snippet().result.unwrap());
    assert_eq!(result.chars().count(), 161);
}

#[test]
fn result_snippets_center_on_the_first_match_and_call_filters_leave_them_unanchored() {
    let row = |flag, regex| {
        let report = json_document(tools("pi").args([flag, regex]));
        assert_eq!(report["total"], 1);
        assert_eq!(report["calls"][0]["entry_id"], "p02");
        assert_eq!(report["calls"][0]["tool"], "bash");
        report["calls"][0].clone()
    };
    for (stale, bearings) in [
        ("STALE|departure", r"bearings.*chart\.txt"),
        ("st.le", r"bearings\.txt"),
    ] {
        assert_eq!(
            row("--result", stale)["result"],
            concat!(
                "…he old tower, and reached the channel. The bearing list was ",
                "stale. The south light was still on, but the last buoy had drifted beyond the edge of the printed ch…",
            )
        );
        let arguments = row("--call", bearings);
        assert_eq!(arguments["arguments"], BASH_ARGUMENTS);
        assert_eq!(arguments["result"], failed_bash_snippet().result.unwrap());
    }
}

#[test]
fn counts_and_tool_counts_follow_the_filters_and_the_limit() {
    for (options, entries, total, counts, sessions) in [
        (vec!["--tool", "missing"], vec![], 0, json!([]), 1),
        (vec!["--errors", "--tool", "read"], vec![], 0, json!([]), 1),
        (
            vec!["--tool", "bash"],
            vec!["p02"],
            1,
            json!([{"tool": "bash", "count": 1}]),
            1,
        ),
        (
            vec![],
            vec!["p06", "p02", "p02"],
            3,
            json!([{"tool": "read", "count": 2}, {"tool": "bash", "count": 1}]),
            1,
        ),
        (
            vec!["--limit", "1"],
            vec!["p06"],
            3,
            json!([{"tool": "read", "count": 2}, {"tool": "bash", "count": 1}]),
            1,
        ),
        (
            vec!["--nested", "--errors"],
            vec!["pn02", "p02"],
            2,
            json!([{"tool": "bash", "count": 2}]),
            2,
        ),
        (
            vec!["--nested", "--errors", "--limit", "1"],
            vec!["pn02"],
            2,
            json!([{"tool": "bash", "count": 2}]),
            2,
        ),
    ] {
        let document = json_document(tools("pi").args(&options));
        let ids: Vec<_> = document["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|call| call["entry_id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, entries, "{options:?}");
        assert_eq!(document["total"], total, "{options:?}");
        assert_eq!(document["by_tool"], counts, "{options:?}");
        assert_eq!(document["scope"]["sessions"], sessions, "{options:?}");
        assert_eq!(document["scope"]["nested"], sessions == 2, "{options:?}");
    }
}

#[test]
fn documents_keep_null_for_a_missing_result() {
    let document = json_document(tools("pi").args(["--limit", "1"]));
    assert_eq!(
        document["calls"],
        json!([{
            "session_id": SESSION, "entry_id": "p06", "call_id": "toolu_pi_pending",
            "timestamp": "2026-01-03T09:00:06.000Z", "tool": "read", "outcome": "none",
            "result_entry_id": null, "arguments": r#"{"path":"tide-table.txt"}"#, "result": null,
        }])
    );
}

#[test]
fn toon_documents_hold_the_same_facts_as_json() {
    for harness in ["pi", "claude-code"] {
        for options in [&[][..], &["--tool", "missing"][..]] {
            let json = json_document(tools(harness).args(options));
            let toon = toon_document(tools(harness).args(options));
            assert_eq!(toon, json);
            if !options.is_empty() {
                assert_eq!(json["calls"], json!([]));
                assert_eq!(json["total"], 0);
                assert_eq!(json["by_tool"], json!([]));
            }
        }
    }
}

#[test]
fn full_pi_preserves_the_complete_result_and_its_blank_lines_in_documents() {
    let options = ["--errors", "--full", "--result", "stale"];
    let json = json_document(tools("pi").args(options));
    let toon = toon_document(tools("pi").args(options));
    assert_eq!(json, toon);
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["total"], 1);
    assert_eq!(json["calls"][0]["result_entry_id"], "p04");
    assert_eq!(json["calls"][0]["arguments"], BASH_ARGUMENTS);
    assert_eq!(
        json["calls"][0]["result"],
        format!("{BASH_RESULT_BODY}\n\n\nCommand exited with code 2")
    );
}

#[test]
fn full_claude_code_joins_all_result_blocks_even_when_only_the_second_matches() {
    let options = ["--tool", "read", "--result", "Maple", "--full"];
    let json = json_document(tools("claude-code").args(options));
    let toon = toon_document(tools("claude-code").args(options));
    assert_eq!(json, toon);
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["total"], 1);
    assert_eq!(rows(&json), [json!(["c02", "Read", "ok"])]);
    assert_eq!(
        json["calls"][0]["arguments"],
        r#"{"file_path":"station.txt"}"#
    );
    assert_eq!(json["calls"][0]["result_entry_id"], "c03");
    assert_eq!(
        json["calls"][0]["result"],
        "Station log: the platform is open.\n\nThe next train stops at Maple Junction."
    );
}

#[test]
fn full_obeys_limit_and_keeps_missing_results_null() {
    for (harness, session, entry, call, timestamp, tool, total, counts, arguments) in [
        (
            "pi",
            SESSION,
            "p06",
            "toolu_pi_pending",
            "2026-01-03T09:00:06.000Z",
            "read",
            3,
            json!([{"tool": "read", "count": 2}, {"tool": "bash", "count": 1}]),
            r#"{"path":"tide-table.txt"}"#,
        ),
        (
            "claude-code",
            "11111111-0000-4000-8000-000000000093",
            "c10",
            "toolu_cc_pending",
            "2026-01-04T09:00:10.000Z",
            "Read",
            5,
            json!([{"tool": "Read", "count": 3}, {"tool": "Bash", "count": 2}]),
            r#"{"file_path":"fare-table.txt"}"#,
        ),
    ] {
        let options = ["--limit", "1", "--full"];
        let json = json_document(tools(harness).args(options));
        let toon = toon_document(tools(harness).args(options));
        assert_eq!(json, toon);
        assert_eq!(json["total"], total);
        assert_eq!(json["by_tool"], counts);
        assert_eq!(json["scope"]["harness"], harness);
        assert_eq!(
            json["calls"],
            json!([{
                "session_id": session, "entry_id": entry, "call_id": call,
                "timestamp": timestamp, "tool": tool,
                "outcome": "none", "result_entry_id": null, "arguments": arguments, "result": null,
            }])
        );
    }
}

#[test]
fn errors_list_only_marked_failures() {
    let document = json_document(tools("pi").arg("--errors"));
    assert_eq!(rows(&document), [json!(["p02", "bash", "error"])]);
    assert_eq!(document["calls"][0]["result_entry_id"], "p04");
    assert_eq!(document["total"], 1);
    assert_eq!(document["by_tool"], json!([{"tool": "bash", "count": 1}]));
}
