use assert_cmd::Command;
use serde_json::json;

mod common;

use common::{assert_runtime_error, json_document, scrubbed_command, toon_document};

const FIRST: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const SECOND: &str = "bbbbbbbb-0000-4000-8000-000000000002";

fn fixture_show() -> Command {
    let mut command = scrubbed_command();
    command.args(["--harness", "pi", "--root", "fixtures/sessions", "show"]);
    command
}

#[test]
fn batch_documents_keep_one_version_and_a_list_of_windows() {
    for format in ["json", "toon"] {
        let output = fixture_show()
            .args([
                "--format", format, "--at", FIRST, "a12", "--at", SECOND, "b6", "--before", "0",
                "--after", "0", "--kinds", "user",
            ])
            .assert()
            .success()
            .stderr("");
        let text = std::str::from_utf8(&output.get_output().stdout).unwrap();
        insta::assert_snapshot!(format!("show_batch_{format}"), format!("{text}<end>"));
    }
}

#[test]
fn a_missing_later_coordinate_fails_without_printing_earlier_windows() {
    for format in ["text", "json", "toon"] {
        for (session, entry) in [("missing-session", "entry"), (SECOND, "missing-entry")] {
            assert_runtime_error(fixture_show().args([
                "--format", format, "--at", FIRST, "a15", "--at", session, entry,
            ]));
        }
    }
}

#[test]
fn batch_documents_match_single_windows_in_request_order_with_repeats() {
    let anchors = [
        (FIRST, "a13"),
        (SECOND, "b5"),
        (FIRST, "a5"),
        (FIRST, "a13"),
    ];
    let options = [
        "--before",
        "1",
        "--after",
        "2",
        "--kinds",
        "user,assistant,tool_result",
        "--exclude",
        "tool_result",
    ];
    let windows: Vec<_> = anchors
        .iter()
        .map(|&(session, entry)| {
            let mut document = json_document(
                fixture_show()
                    .args([session, "--around", entry])
                    .args(options),
            );
            assert_eq!(
                document.as_object_mut().unwrap().remove("schema_version"),
                Some(json!(1))
            );
            document
        })
        .collect();
    let batch = || {
        let mut command = fixture_show();
        command.args(options);
        for (session, entry) in anchors {
            command.args(["--at", session, entry]);
        }
        command
    };
    let expected = json!({"schema_version": 1, "windows": windows});
    assert_eq!(json_document(&mut batch()), expected);
    assert_eq!(toon_document(&mut batch()), expected);
}

#[test]
fn a_batch_defaults_to_five_entries_on_each_side_of_each_anchor() {
    let document = json_document(fixture_show().args(["--at", SECOND, "b7", "--at", SECOND, "b8"]));
    let windows = document["windows"].as_array().unwrap();
    assert_eq!(windows.len(), 2);
    for (window, (first, last)) in windows.iter().zip([("b2", "b12"), ("b3", "b13")]) {
        let entries = window["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 11);
        assert_eq!(entries.first().unwrap()["id"], first);
        assert_eq!(entries.last().unwrap()["id"], last);
    }
}

#[test]
fn a_batch_accepts_sixteen_pairs_with_twenty_entries_on_each_side() {
    let document = json_document(
        fixture_show()
            .args(["--at", FIRST, "a15"].repeat(16))
            .args(["--before", "20", "--after", "20"]),
    );
    assert_eq!(document["windows"].as_array().unwrap().len(), 16);
}

#[test]
fn a_batch_of_one_with_zero_counts_prints_only_the_anchor() {
    let document =
        json_document(fixture_show().args(["--at", FIRST, "a15", "--before", "0", "--after", "0"]));
    assert_eq!(document["schema_version"], 1);
    let windows = document["windows"].as_array().unwrap();
    assert_eq!(windows.len(), 1);
    let window = &windows[0];
    assert!(window.get("schema_version").is_none());
    assert_eq!(window["session_id"], FIRST);
    assert_eq!(window["anchor_id"], "a15");
    assert_eq!(
        window["entries"],
        json!([{
            "id": "a15",
            "timestamp": "2026-01-02T09:01:05.000Z",
            "boundary": null,
            "blocks": [{"kind": "user", "text": "Echo valley signal."}]
        }])
    );
}
