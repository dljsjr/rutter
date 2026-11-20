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
            "1. 2026-01-03T09:00:02.000Z  \"\"  error  session sample  entry call\n",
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
fn unmatched_output_joins_its_first_and_last_eighty_collapsed_characters() {
    let report: Value = serde_json::from_str(&run(tools("pi").arg("--format=json"))).unwrap();
    let output = report["calls"][1]["output"].as_str().unwrap();
    assert_eq!(
        output,
        concat!(
            "Chart check began at the east light. The route crossed the harbor, turned past t",
            "…",
            " chart. Inspect the next tide table before departure. Command exited with code 2",
        )
    );
    assert_eq!(output.chars().count(), 161);
}

#[test]
fn text_filters_match_call_arguments_or_results_and_center_matching_output() {
    for (flag, stale, bearings) in [
        ("--keyword", "STALE", "bearings chart.txt"),
        ("--regex", "st.le", r"bearings\.txt"),
    ] {
        let row = |query| {
            let report: Value =
                serde_json::from_str(&run(tools("pi").args(["--format=json", flag, query])))
                    .unwrap();
            assert_eq!(report["total"], 1);
            assert_eq!(report["calls"][0]["entry_id"], "p02");
            assert_eq!(report["calls"][0]["tool"], "bash");
            report["calls"][0].clone()
        };
        assert_eq!(
            row(stale)["output"],
            concat!(
                "…he old tower, and reached the channel. The bearing list was ",
                "stale. The south light was still on, but the last buoy had drifted beyond the edge of the printed ch…",
            )
        );
        let arguments = row(bearings);
        assert_eq!(
            arguments["arguments"],
            r#"{"command":"grep -f bearings.txt chart.txt"}"#
        );
        assert!(
            arguments["output"]
                .as_str()
                .unwrap()
                .starts_with("Chart check began at the east light.")
        );
        assert!(
            arguments["output"]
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
                        "1. 2026-01-03T09:00:06.000Z  read  none  session aaaaaaaa-0000-4000-8000-000000000093  entry p06\n",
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
            "  \"schema_version\": 1,\n",
            "  \"calls\": [\n",
            "    {\n",
            "      \"session_id\": \"aaaaaaaa-0000-4000-8000-000000000093\",\n",
            "      \"entry_id\": \"p06\",\n",
            "      \"timestamp\": \"2026-01-03T09:00:06.000Z\",\n",
            "      \"tool\": \"read\",\n",
            "      \"outcome\": \"none\",\n",
            "      \"result_entry_id\": null,\n",
            "      \"arguments\": \"{\\\"path\\\":\\\"tide-table.txt\\\"}\",\n",
            "      \"output\": null\n",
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
            "schema_version: 1\n",
            "calls[1]{session_id,entry_id,timestamp,tool,outcome,result_entry_id,arguments,output}:\n",
            "  aaaaaaaa-0000-4000-8000-000000000093,p06,\"2026-01-03T09:00:06.000Z\",read,none,null,\"{\\\"path\\\":\\\"tide-table.txt\\\"}\",null\n",
            "total: 3\n",
            "by_tool[2]{tool,count}:\n",
            "  read,2\n",
            "  bash,1\n",
            "scope:\n",
            "  sessions: 1\n",
            "  harness: pi\n",
            "  project: null\n",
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
fn errors_renders_only_marked_failures_with_the_failed_call_count() {
    assert_eq!(
        run(tools("pi").arg("--errors")),
        concat!(
            "1. 2026-01-03T09:00:02.000Z  bash  error  session aaaaaaaa-0000-4000-8000-000000000093  entry p02\n",
            "    {\"command\":\"grep -f bearings.txt chart.txt\"}\n",
            "    result p04: Chart check began at the east light. The route crossed the harbor, turned past t… chart. Inspect the next tide table before departure. Command exited with code 2\n\n",
            "1 failed call.\nBy tool: bash 1.\nScope: 1 session; harness pi.\n",
        )
    );
}
