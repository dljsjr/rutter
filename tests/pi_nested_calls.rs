use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::json_document as report;

fn rutter() -> Command {
    let mut command = common::scrubbed_command();
    command.args(["--harness", "pi", "--root", "fixtures/tools/pi-nested"]);
    command
}

#[test]
fn errors_list_script_calls_with_a_failed_nested_call_or_an_error_flag() {
    let report = report(rutter().args(["tools", "--errors"]));
    let rows: Vec<_> = report["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| {
            json!([
                call["entry_id"],
                call["call_id"],
                call["outcome"],
                call["result_entry_id"]
            ])
        })
        .collect();
    assert_eq!(
        rows,
        [
            json!(["s12", "toolu_pi_script_large", "error", "s13"]),
            json!(["s08", "toolu_pi_script_throw", "error", "s09"]),
            json!(["s06", "toolu_pi_script_two", "error", "s07"]),
            json!(["s04", "toolu_pi_script_bash", "error", "s05"]),
        ]
    );
    assert_eq!(report["total"], 4);
    assert_eq!(report["by_tool"], json!([{"tool": "codemode", "count": 4}]));
}

#[test]
fn tools_inner_reports_the_failed_call_without_inventing_its_output() {
    let document = report(rutter().args([
        "tools",
        "--inner",
        "--tool",
        "write",
        "--errors",
        "--result=permission denied",
        "--full",
    ]));
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["total"], 1);
    let call = &document["calls"][0];
    assert_eq!(call["call_id"], "toolu_pi_script_large/2");
    assert_eq!(
        call["parent"],
        json!({"call_id": "toolu_pi_script_large", "entry_id": "s13", "attribution": "recorded"})
    );
    assert_eq!(call["arguments"], Value::Null);
    assert_eq!(call["arguments_bytes"], 9240);
    assert_eq!(call["result"], Value::Null);
    assert_eq!(
        call["failure"],
        "EACCES: permission denied, open 'manifest.txt'"
    );
}

#[test]
fn full_gives_the_failure_texts_of_nested_calls_after_the_script_output() {
    let report = report(rutter().args(["tools", "--errors", "--full", "--call", "moorings"]));
    assert_eq!(report["total"], 1);
    assert_eq!(report["by_tool"], json!([{"tool": "codemode", "count": 1}]));
    let call = &report["calls"][0];
    assert_eq!(call["entry_id"], "s06");
    assert_eq!(call["call_id"], "toolu_pi_script_two");
    assert_eq!(call["outcome"], "error");
    assert_eq!(call["result_entry_id"], "s07");
    assert_eq!(
        call["arguments"],
        r#"{"code":"await tools.edit({ path: \"moorings.txt\", edits: [{ oldText: \"pier 2\", newText: \"pier 3\" }] }).catch(() => {});\nconst count = await tools.bash({ command: \"wc -l ropes.txt\" });\ntext(count.output);"}"#
    );
    assert_eq!(
        call["result"],
        concat!(
            "Script completed\nWall time 0.3 seconds\nOutput:\n",
            "\n\nundefined",
            "\n\nCould not find the exact text in moorings.txt. The old text must match exactly.",
            "\n\nwc: ropes.txt: open: No such file or directory\n\n\nCommand exited with code 1",
        )
    );
}

#[test]
fn the_result_snippet_of_a_script_call_joins_all_of_its_blocks() {
    let report = common::json_document(rutter().args(["tools", "--call", "berths"]));
    assert_eq!(report["total"], 1);
    let call = &report["calls"][0];
    assert_eq!(call["result_entry_id"], "s05");
    assert_eq!(
        call["result"],
        "Script completed Wall time 0.2 seconds Output: No berth list. grep: berths.txt: No such file or directory Command exited with code 2"
    );
}

#[test]
fn a_long_script_result_snippet_keeps_the_first_and_last_eighty_characters_of_all_blocks() {
    let report = common::json_document(rutter().args(["tools", "--call", "moorings"]));
    assert_eq!(report["total"], 1);
    let call = &report["calls"][0];
    assert_eq!(call["result_entry_id"], "s07");
    assert_eq!(
        call["result"],
        concat!(
            "Script completed Wall time 0.3 seconds Output: undefined Could not find the exac",
            "…",
            "actly. wc: ropes.txt: open: No such file or directory Command exited with code 1",
        )
    );
}

#[test]
fn a_result_filter_still_quotes_the_first_matching_block_of_a_script_result() {
    let report = common::json_document(rutter().args(["tools", "--result", "ropes"]));
    assert_eq!(report["total"], 1);
    let call = &report["calls"][0];
    assert_eq!(call["result_entry_id"], "s07");
    assert_eq!(
        call["result"],
        "wc: ropes.txt: open: No such file or directory Command exited with code 1"
    );
}

#[test]
fn a_tool_result_search_finds_the_failure_text_of_a_nested_call() {
    let report = report(rutter().args([
        "search",
        "--keyword",
        "permission denied",
        "--kinds",
        "tool_result",
    ]));
    assert_eq!(report["total"], 1);
    let hit = &report["hits"][0];
    assert_eq!(hit["entry_id"], "s13");
    assert_eq!(hit["kind"], "tool_result");
    assert_eq!(
        hit["snippet"],
        "EACCES: permission denied, open 'manifest.txt'"
    );
}
