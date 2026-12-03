use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

fn rutter() -> Command {
    let mut command = common::scrubbed_command();
    command.args(["--harness", "pi", "--root", "fixtures/tools/pi-nested"]);
    command
}

fn report(command: &mut Command) -> Value {
    let output = command.arg("--format=json").assert().success().stderr("");
    serde_json::from_slice(&output.get_output().stdout).unwrap()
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
fn full_prints_the_failure_texts_of_nested_calls_after_the_script_output() {
    let output = rutter()
        .args(["tools", "--errors", "--full", "--call", "moorings"])
        .assert()
        .success()
        .stderr("");
    assert_eq!(
        String::from_utf8(output.get_output().stdout.clone()).unwrap(),
        concat!(
            "1. 2026-01-02T09:00:06.000Z  codemode  error  session aaaaaaaa-0000-4000-8000-000000000130  entry s06  call toolu_pi_script_two\n",
            r#"    {"code":"await tools.edit({ path: \"moorings.txt\", edits: [{ oldText: \"pier 2\", newText: \"pier 3\" }] }).catch(() => {});\nconst count = await tools.bash({ command: \"wc -l ropes.txt\" });\ntext(count.output);"}"#,
            "\n",
            "    result s07:\n",
            "    Script completed\n",
            "    Wall time 0.3 seconds\n",
            "    Output:\n",
            "\n",
            "\n",
            "    undefined\n",
            "\n",
            "    Could not find the exact text in moorings.txt. The old text must match exactly.\n",
            "\n",
            "    wc: ropes.txt: open: No such file or directory\n",
            "\n",
            "\n",
            "    Command exited with code 1\n",
            "\n",
            "1 failed call.\n",
            "By tool: codemode 1.\n",
            "Scope: 1 session; harness pi.\n",
        )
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
