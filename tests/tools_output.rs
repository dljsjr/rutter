use assert_cmd::Command;
use serde_json::Value;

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

fn run(command: &mut Command) -> String {
    let result = command.assert().success().stderr("");
    String::from_utf8(result.get_output().stdout.clone()).unwrap()
}

#[test]
fn text_quotes_an_empty_tool_name_but_documents_keep_it_empty() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("sample.jsonl"), concat!(
        "{\"type\":\"message\",\"id\":\"call\",\"timestamp\":\"2026-01-03T09:00:02.000Z\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"toolCall\",\"id\":\"tool1\",\"name\":\"\",\"arguments\":{}}]}}\n",
        "{\"type\":\"message\",\"id\":\"result\",\"timestamp\":\"2026-01-03T09:00:03.000Z\",\"message\":{\"role\":\"toolResult\",\"toolCallId\":\"tool1\",\"toolName\":\"\",\"isError\":true,\"content\":\"Tool not found\"}}\n",
    )).unwrap();
    let render = |format| {
        run(common::scrubbed_command()
            .arg("--session-dir")
            .arg(directory.path())
            .args(["tools", "--format", format]))
    };
    assert_eq!(
        render("text"),
        concat!(
            "1. 2026-01-03T09:00:02.000Z  \"\"  error  session sample  entry call  call tool1\n",
            "    {}\n",
            "    result result: Tool not found\n\n",
            "1 call.\nBy tool: \"\" 1.\nScope: 1 session; harness pi.\n",
        )
    );
    let json: Value = serde_json::from_str(&render("json")).unwrap();
    let toon: Value = toon_format::decode_default(&render("toon")).unwrap();
    for document in [json, toon] {
        assert_eq!(document["calls"][0]["tool"], "");
        assert_eq!(document["by_tool"][0]["tool"], "");
    }
}

#[test]
fn unmatched_result_joins_its_first_and_last_eighty_collapsed_characters() {
    let report: Value = serde_json::from_str(&run(tools("pi").arg("--format=json"))).unwrap();
    let result = report["calls"][1]["result"].as_str().unwrap();
    assert_eq!(
        result,
        concat!(
            "Chart check began at the east light. The route crossed the harbor, turned past t",
            "…",
            " chart. Inspect the next tide table before departure. Command exited with code 2",
        )
    );
    assert_eq!(result.chars().count(), 161);
}

#[test]
fn result_snippets_center_on_the_first_match_and_call_filters_leave_them_unanchored() {
    let row = |flag, regex| {
        let report: Value =
            serde_json::from_str(&run(tools("pi").args(["--format=json", flag, regex]))).unwrap();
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
        assert_eq!(
            arguments["arguments"],
            r#"{"command":"grep -f bearings.txt chart.txt"}"#
        );
        assert!(
            arguments["result"]
                .as_str()
                .unwrap()
                .starts_with("Chart check began at the east light.")
        );
        assert!(
            arguments["result"]
                .as_str()
                .unwrap()
                .ends_with("Command exited with code 2")
        );
    }
}

#[test]
fn text_prints_all_count_forms_and_only_lists_tools_when_calls_match() {
    for (options, counts) in [
        (vec!["--tool", "missing"], "No calls.\n"),
        (vec!["--errors", "--tool", "read"], "No failed calls.\n"),
        (vec!["--tool", "bash"], "1 call.\nBy tool: bash 1.\n"),
        (vec![], "3 calls.\nBy tool: read 2, bash 1.\n"),
        (
            vec!["--limit", "1"],
            "Showing 1 of 3 calls.\nBy tool: read 2, bash 1.\n",
        ),
        (
            vec!["--nested", "--errors"],
            "2 failed calls.\nBy tool: bash 2.\n",
        ),
        (
            vec!["--nested", "--errors", "--limit", "1"],
            "Showing 1 of 2 failed calls.\nBy tool: bash 2.\n",
        ),
    ] {
        let nested = options.contains(&"--nested");
        let no_calls = counts.starts_with("No ");
        let scope = if nested {
            "Scope: 2 sessions; harness pi; nested sessions included.\n"
        } else {
            "Scope: 1 session; harness pi.\n"
        };
        let output = run(tools("pi").args(&options));
        let expected = format!("{counts}{scope}");
        if options == ["--limit", "1"] {
            assert_eq!(
                output,
                format!(
                    concat!(
                        "1. 2026-01-03T09:00:06.000Z  read  none  session aaaaaaaa-0000-4000-8000-000000000093  entry p06  call toolu_pi_pending\n",
                        "    {{\"path\":\"tide-table.txt\"}}\n",
                        "    no result\n\n",
                        "{}",
                    ),
                    expected
                )
            );
        } else if no_calls {
            assert_eq!(output, expected, "{options:?}");
        } else {
            assert!(
                output.ends_with(&format!("\n\n{expected}")),
                "{options:?}: {output}"
            );
        }
    }
}

#[test]
fn json_lists_every_key_in_order_and_keeps_null_for_a_missing_result() {
    let output = run(tools("pi").args(["--format=json", "--limit", "1"]));
    assert_eq!(
        output,
        concat!(
            "{\n",
            "  \"schema_version\": 2,\n",
            "  \"calls\": [\n",
            "    {\n",
            "      \"session_id\": \"aaaaaaaa-0000-4000-8000-000000000093\",\n",
            "      \"entry_id\": \"p06\",\n",
            "      \"call_id\": \"toolu_pi_pending\",\n",
            "      \"timestamp\": \"2026-01-03T09:00:06.000Z\",\n",
            "      \"tool\": \"read\",\n",
            "      \"outcome\": \"none\",\n",
            "      \"result_entry_id\": null,\n",
            "      \"arguments\": \"{\\\"path\\\":\\\"tide-table.txt\\\"}\",\n",
            "      \"result\": null\n",
            "    }\n",
            "  ],\n",
            "  \"total\": 3,\n",
            "  \"by_tool\": [\n",
            "    {\n",
            "      \"tool\": \"read\",\n",
            "      \"count\": 2\n",
            "    },\n",
            "    {\n",
            "      \"tool\": \"bash\",\n",
            "      \"count\": 1\n",
            "    }\n",
            "  ],\n",
            "  \"scope\": {\n",
            "    \"sessions\": 1,\n",
            "    \"harness\": \"pi\",\n",
            "    \"project\": null,\n",
            "    \"exclude_projects\": [],\n",
            "    \"session\": null,\n",
            "    \"since\": null,\n",
            "    \"until\": null,\n",
            "    \"nested\": false,\n",
            "    \"active_excluded\": false\n",
            "  }\n",
            "}\n",
        )
    );
}

#[test]
fn toon_lists_every_key_in_order_with_the_same_facts_as_json() {
    let run = |harness, format, extra: &[&str]| {
        run(tools(harness).args(["--format", format]).args(extra))
    };
    assert_eq!(
        run("pi", "toon", &["--limit", "1"]),
        concat!(
            "schema_version: 2\n",
            "calls[1]{session_id,entry_id,call_id,timestamp,tool,outcome,result_entry_id,arguments,result}:\n",
            "  aaaaaaaa-0000-4000-8000-000000000093,p06,toolu_pi_pending,\"2026-01-03T09:00:06.000Z\",read,none,null,\"{\\\"path\\\":\\\"tide-table.txt\\\"}\",null\n",
            "total: 3\n",
            "by_tool[2]{tool,count}:\n",
            "  read,2\n",
            "  bash,1\n",
            "scope:\n",
            "  sessions: 1\n",
            "  harness: pi\n",
            "  project: null\n",
            "  exclude_projects: []\n",
            "  session: null\n",
            "  since: null\n",
            "  until: null\n",
            "  nested: false\n",
            "  active_excluded: false\n",
        )
    );
    for harness in ["pi", "claude-code"] {
        for options in [&[][..], &["--tool", "missing"][..]] {
            let json: Value = serde_json::from_str(&run(harness, "json", options)).unwrap();
            let toon: Value = toon_format::decode_default(&run(harness, "toon", options)).unwrap();
            assert_eq!(toon, json);
            if !options.is_empty() {
                assert_eq!(json["calls"], serde_json::json!([]));
                assert_eq!(json["total"], 0);
                assert_eq!(json["by_tool"], serde_json::json!([]));
            }
        }
    }
}

#[test]
fn full_pi_preserves_the_complete_result_and_its_blank_lines_in_text_and_documents() {
    const ARGUMENTS: &str = r#"{"command":"grep -f bearings.txt chart.txt"}"#;
    const RESULT_BODY: &str = "Chart check began at the east light. The route crossed the harbor, turned past the old tower, and reached the channel. The bearing list was stale. The south light was still on, but the last buoy had drifted beyond the edge of the printed chart. Inspect the next tide table before departure.";
    let render = |format| {
        run(tools("pi").args([
            "--errors", "--full", "--result", "stale", "--format", format,
        ]))
    };
    assert_eq!(
        render("text"),
        format!(
            concat!(
                "1. 2026-01-03T09:00:02.000Z  bash  error  session aaaaaaaa-0000-4000-8000-000000000093  entry p02  call toolu_pi_bash\n",
                "    {}\n",
                "    result p04:\n",
                "    {}\n\n\n",
                "    Command exited with code 2\n\n",
                "1 failed call.\nBy tool: bash 1.\nScope: 1 session; harness pi.\n",
            ),
            ARGUMENTS, RESULT_BODY
        )
    );
    let json: Value = serde_json::from_str(&render("json")).unwrap();
    let toon: Value = toon_format::decode_default(&render("toon")).unwrap();
    assert_eq!(json, toon);
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["total"], 1);
    assert_eq!(json["calls"][0]["result_entry_id"], "p04");
    assert_eq!(json["calls"][0]["arguments"], ARGUMENTS);
    assert_eq!(
        json["calls"][0]["result"],
        format!("{RESULT_BODY}\n\n\nCommand exited with code 2")
    );
}

#[test]
fn full_claude_code_joins_all_result_blocks_even_when_only_the_second_matches() {
    let render = |format| {
        run(tools("claude-code").args([
            "--tool", "read", "--result", "Maple", "--full", "--format", format,
        ]))
    };
    assert_eq!(
        render("text"),
        concat!(
            "1. 2026-01-04T09:00:02.000Z  Read  ok  session 11111111-0000-4000-8000-000000000093  entry c02  call toolu_cc_read\n",
            "    {\"file_path\":\"station.txt\"}\n",
            "    result c03:\n",
            "    Station log: the platform is open.\n\n",
            "    The next train stops at Maple Junction.\n\n",
            "1 call.\nBy tool: Read 1.\nScope: 1 session; harness claude-code.\n",
        )
    );
    let json: Value = serde_json::from_str(&render("json")).unwrap();
    let toon: Value = toon_format::decode_default(&render("toon")).unwrap();
    assert_eq!(json, toon);
    assert_eq!(json["schema_version"], 2);
    assert_eq!(json["total"], 1);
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
            "aaaaaaaa-0000-4000-8000-000000000093",
            "p06",
            "toolu_pi_pending",
            "2026-01-03T09:00:06.000Z",
            "read",
            3,
            "read 2, bash 1",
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
            "Read 3, Bash 2",
            r#"{"file_path":"fare-table.txt"}"#,
        ),
    ] {
        let render =
            |format| run(tools(harness).args(["--limit", "1", "--full", "--format", format]));
        assert_eq!(
            render("text"),
            format!(
                "1. {timestamp}  {tool}  none  session {session}  entry {entry}  call {call}\n    {arguments}\n    no result\n\nShowing 1 of {total} calls.\nBy tool: {counts}.\nScope: 1 session; harness {harness}.\n"
            ),
        );
        let json: Value = serde_json::from_str(&render("json")).unwrap();
        let toon: Value = toon_format::decode_default(&render("toon")).unwrap();
        assert_eq!(json, toon);
        assert_eq!(json["total"], total);
        assert_eq!(
            json["calls"],
            serde_json::json!([{
                "session_id": session, "entry_id": entry, "call_id": call,
                "timestamp": timestamp, "tool": tool,
                "outcome": "none", "result_entry_id": null, "arguments": arguments, "result": null,
            }])
        );
    }
}

#[test]
fn errors_renders_only_marked_failures_with_the_failed_call_count() {
    assert_eq!(
        run(tools("pi").arg("--errors")),
        concat!(
            "1. 2026-01-03T09:00:02.000Z  bash  error  session aaaaaaaa-0000-4000-8000-000000000093  entry p02  call toolu_pi_bash\n",
            "    {\"command\":\"grep -f bearings.txt chart.txt\"}\n",
            "    result p04: Chart check began at the east light. The route crossed the harbor, turned past t… chart. Inspect the next tide table before departure. Command exited with code 2\n\n",
            "1 failed call.\nBy tool: bash 1.\nScope: 1 session; harness pi.\n",
        )
    );
}
