use std::path::Path;

use rutter::format::Format;
use rutter::harness::{
    Harness, InnerArguments, InnerCall, InnerOutcome, InnerParent, ParentAttribution,
};
use rutter::query::parse_regex;
use rutter::scope::{Location, Scope, Source, Target};
use rutter::time::{self, TimeRange};
use rutter::tools::inner::{call_row, matches};
use rutter::tools::{Filters, ToolPattern, inner_tools};
use serde_json::{Value, json};

const NESTED: &str = "fixtures/tools/pi-nested";

fn source(harness: Harness, root: &str) -> Source {
    Source {
        harness,
        location: Location::Root(root.into()),
    }
}

fn everything() -> Scope {
    Scope {
        target: Target::All,
        exclude_projects: vec![],
        active: vec![],
        active_file: None,
        nested: false,
    }
}

fn unfiltered() -> Filters<'static> {
    Filters {
        errors: false,
        tool: None,
        call: None,
        result: None,
    }
}

fn report(source: &Source, filters: Filters<'_>, limit: usize, full: bool) -> Value {
    let text = inner_tools(
        source,
        &everything(),
        &TimeRange::default(),
        filters,
        limit,
        full,
        Format::Json,
    )
    .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_history_without_inner_calls_reports_none() {
    let document = report(
        &source(Harness::Pi, "fixtures/tools/pi"),
        unfiltered(),
        20,
        false,
    );
    assert_eq!(document["schema_version"], 1);
    assert_eq!(document["calls"], json!([]));
    assert_eq!(document["total"], 0);
    assert_eq!(document["by_tool"], json!([]));
    assert_eq!(document["scope"]["sessions"], 1);
    assert_eq!(document["scope"]["harness"], "pi");
}

fn pi_nested() -> Source {
    source(Harness::Pi, NESTED)
}

fn call_ids(document: &Value) -> Vec<&str> {
    document["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| call["call_id"].as_str().unwrap())
        .collect()
}

#[test]
fn inner_calls_are_listed_newest_first_and_in_source_order_within_one_record() {
    let document = report(&pi_nested(), unfiltered(), 20, false);
    assert_eq!(
        call_ids(&document),
        [
            "toolu_pi_script_large/1",
            "toolu_pi_script_large/2",
            "toolu_pi_script_early/1",
            "toolu_pi_script_early/2",
            "toolu_pi_script_throw/1",
            "toolu_pi_script_two/1",
            "toolu_pi_script_two/2",
            "toolu_pi_script_bash/1",
            "toolu_pi_script_bash/2",
            "toolu_pi_script_ok/1",
        ]
    );
    assert_eq!(document["total"], 10);
}

fn row<'a>(document: &'a Value, call_id: &str) -> &'a Value {
    document["calls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|call| call["call_id"] == call_id)
        .unwrap()
}

#[test]
fn an_inner_row_gives_its_coordinates_parent_arguments_and_failure_apart_from_the_result() {
    let document = report(&pi_nested(), unfiltered(), 20, false);
    assert_eq!(
        *row(&document, "toolu_pi_script_bash/2"),
        json!({
            "session_id": "aaaaaaaa-0000-4000-8000-000000000130",
            "record_id": "s05",
            "call_id": "toolu_pi_script_bash/2",
            "timestamp": "2026-01-02T09:00:05.000Z",
            "tool": "bash",
            "outcome": "error",
            "parent": {
                "call_id": "toolu_pi_script_bash",
                "entry_id": "s05",
                "attribution": "recorded",
            },
            "arguments": r#"{"command":"grep free berths.txt"}"#,
            "arguments_bytes": null,
            "result": null,
            "failure": "grep: berths.txt: No such file or directory Command exited with code 2",
        })
    );
}

#[test]
fn omitted_arguments_give_their_byte_count_and_stay_apart_from_the_unrecorded_result() {
    let document = report(&pi_nested(), unfiltered(), 20, false);
    let call = row(&document, "toolu_pi_script_large/2");
    assert_eq!(call["arguments"], Value::Null);
    assert_eq!(call["arguments_bytes"], 9240);
    assert_eq!(call["result"], Value::Null);
    assert_eq!(
        call["failure"],
        "EACCES: permission denied, open 'manifest.txt'"
    );
}

#[test]
fn errors_keeps_only_the_error_outcome_and_not_unfinished_calls() {
    let filters = Filters {
        errors: true,
        ..unfiltered()
    };
    let document = report(&pi_nested(), filters, 20, false);
    assert_eq!(
        call_ids(&document),
        [
            "toolu_pi_script_large/2",
            "toolu_pi_script_two/1",
            "toolu_pi_script_two/2",
            "toolu_pi_script_bash/2",
        ]
    );
    assert_eq!(document["total"], 4);
}

#[test]
fn the_tool_filter_matches_inner_tool_names_not_the_name_of_the_script() {
    for (pattern, expected) in [
        ("WRI*", &["toolu_pi_script_large/2"][..]),
        ("codemode", &[][..]),
    ] {
        let pattern = ToolPattern::parse(pattern).unwrap();
        let filters = Filters {
            tool: Some(&pattern),
            ..unfiltered()
        };
        let document = report(&pi_nested(), filters, 20, false);
        assert_eq!(call_ids(&document), expected);
    }
}

#[test]
fn the_call_filter_matches_the_tool_name_followed_by_the_recorded_arguments() {
    for (pattern, expected) in [
        (r#"^BASH \{"command":"wc"#, &["toolu_pi_script_two/2"][..]),
        (r"moorings\.txt", &["toolu_pi_script_two/1"][..]),
        ("^write$", &["toolu_pi_script_large/2"][..]),
        ("manifest", &[][..]),
    ] {
        let regex = parse_regex(pattern).unwrap();
        let filters = Filters {
            call: Some(&regex),
            ..unfiltered()
        };
        let document = report(&pi_nested(), filters, 20, false);
        assert_eq!(call_ids(&document), expected, "{pattern}");
    }
}

#[test]
fn the_result_filter_matches_recorded_failure_text_and_not_the_arguments_or_script_output() {
    for (pattern, expected) in [
        ("PERMISSION denied", &["toolu_pi_script_large/2"][..]),
        (r"exited with code 2", &["toolu_pi_script_bash/2"][..]),
        ("dock-log", &[][..]),
        ("No berth list", &[][..]),
    ] {
        let regex = parse_regex(pattern).unwrap();
        let filters = Filters {
            result: Some(&regex),
            ..unfiltered()
        };
        let document = report(&pi_nested(), filters, 20, false);
        assert_eq!(call_ids(&document), expected, "{pattern}");
    }
}

#[test]
fn time_bounds_select_inner_calls_by_the_time_the_transcript_records_them() {
    let zone = jiff::tz::TimeZone::UTC;
    let range = TimeRange {
        since: Some(time::since("2026-01-02T09:00:07Z", &zone).unwrap()),
        until: Some(time::until("2026-01-02T09:00:11Z", &zone).unwrap()),
    };
    let text = inner_tools(
        &pi_nested(),
        &everything(),
        &range,
        unfiltered(),
        20,
        false,
        Format::Json,
    )
    .unwrap();
    let document: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        call_ids(&document),
        [
            "toolu_pi_script_throw/1",
            "toolu_pi_script_two/1",
            "toolu_pi_script_two/2",
        ]
    );
    assert_eq!(document["total"], 3);
    assert_eq!(document["scope"]["since"], "2026-01-02T09:00:07.000Z");
    assert_eq!(document["scope"]["until"], "2026-01-02T09:00:11.000Z");
}

#[test]
fn combined_filters_must_all_hold() {
    let bash = ToolPattern::parse("bash").unwrap();
    let read = ToolPattern::parse("read").unwrap();
    let ropes = parse_regex("ropes").unwrap();
    let missing_file = parse_regex("No such file").unwrap();
    let all = Filters {
        errors: true,
        tool: Some(&bash),
        call: Some(&ropes),
        result: Some(&missing_file),
    };
    assert_eq!(
        call_ids(&report(&pi_nested(), all, 20, false)),
        ["toolu_pi_script_two/2"]
    );
    let without_call = Filters {
        errors: true,
        tool: Some(&bash),
        call: None,
        result: Some(&missing_file),
    };
    assert_eq!(
        call_ids(&report(&pi_nested(), without_call, 20, false)),
        ["toolu_pi_script_two/2", "toolu_pi_script_bash/2"]
    );
    let failed_reads = Filters {
        errors: true,
        tool: Some(&read),
        ..unfiltered()
    };
    assert_eq!(report(&pi_nested(), failed_reads, 20, false)["total"], 0);
}

#[test]
fn counts_cover_every_match_before_the_limit() {
    let document = report(&pi_nested(), unfiltered(), 1, false);
    assert_eq!(call_ids(&document), ["toolu_pi_script_large/1"]);
    assert_eq!(document["total"], 10);
    assert_eq!(
        document["by_tool"],
        json!([
            {"tool": "bash", "count": 4},
            {"tool": "read", "count": 4},
            {"tool": "edit", "count": 1},
            {"tool": "write", "count": 1},
        ])
    );
    let errors = Filters {
        errors: true,
        ..unfiltered()
    };
    let document = report(&pi_nested(), errors, 1, false);
    assert_eq!(call_ids(&document), ["toolu_pi_script_large/2"]);
    assert_eq!(document["total"], 4);
    assert_eq!(
        document["by_tool"],
        json!([
            {"tool": "bash", "count": 2},
            {"tool": "edit", "count": 1},
            {"tool": "write", "count": 1},
        ])
    );
}

#[test]
fn full_keeps_the_recorded_text_with_its_line_breaks() {
    let regex = parse_regex("berths").unwrap();
    let filters = Filters {
        errors: true,
        call: Some(&regex),
        ..unfiltered()
    };
    let document = report(&pi_nested(), filters, 20, true);
    let call = row(&document, "toolu_pi_script_bash/2");
    assert_eq!(call["arguments"], r#"{"command":"grep free berths.txt"}"#);
    assert_eq!(
        call["failure"],
        "grep: berths.txt: No such file or directory\n\n\nCommand exited with code 2"
    );
}

fn write_rows(root: &Path, file: &str, rows: &[Value]) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(path, text).unwrap();
}

/// A pi tool result whose script made the given inner calls.
fn script_result(entry: &str, timestamp: &str, calls: Value) -> Value {
    json!({"type": "message", "id": entry, "timestamp": timestamp,
        "message": {"role": "toolResult", "toolCallId": format!("script-{entry}"),
            "content": "done", "nestedCalls": {"calls": calls, "complete": true}}})
}

fn failed_inner(id: &str, name: &str, arguments: Value, error: &str) -> Value {
    json!({"id": id, "name": name, "status": "error", "arguments": arguments, "error": error})
}

#[test]
fn excerpts_center_on_their_own_filter_match_and_otherwise_keep_the_start_or_both_ends() {
    let root = tempfile::tempdir().unwrap();
    let a = |count| "a".repeat(count);
    let b = |count| "b".repeat(count);
    let x = |count| "x".repeat(count);
    let y = |count| "y".repeat(count);
    write_rows(
        root.path(),
        "project/session.jsonl",
        &[script_result(
            "r1",
            "2026-01-03T09:00:00.000Z",
            json!([failed_inner(
                "script-r1/1",
                "bash",
                json!({"command": format!("echo {} NEEDLE {}", a(200), b(200))}),
                &format!("head {} SPLINTER {} tail", x(200), y(200)),
            )]),
        )],
    );
    let source = source(Harness::Pi, root.path().to_str().unwrap());
    let start_of_arguments = format!(r#"{{"command":"echo {}…"#, a(143));
    let ends_of_failure = format!("head {}…{} tail", x(75), y(75));

    let plain = report(&source, unfiltered(), 20, false);
    assert_eq!(plain["calls"][0]["arguments"], start_of_arguments);
    assert_eq!(plain["calls"][0]["failure"], ends_of_failure);

    let needle = parse_regex("needle").unwrap();
    let filters = Filters {
        call: Some(&needle),
        ..unfiltered()
    };
    let by_call = report(&source, filters, 20, false);
    assert_eq!(
        by_call["calls"][0]["arguments"],
        format!("…{} NEEDLE {}…", a(59), b(93))
    );
    assert_eq!(by_call["calls"][0]["failure"], ends_of_failure);

    let splinter = parse_regex("splinter").unwrap();
    let filters = Filters {
        result: Some(&splinter),
        ..unfiltered()
    };
    let by_result = report(&source, filters, 20, false);
    assert_eq!(by_result["calls"][0]["arguments"], start_of_arguments);
    assert_eq!(
        by_result["calls"][0]["failure"],
        format!("…{} SPLINTER {}…", x(59), y(91))
    );
}

#[test]
fn calls_at_one_time_sort_by_session_and_keep_source_order_whatever_their_ids() {
    let root = tempfile::tempdir().unwrap();
    let time = "2026-01-03T09:00:00.000Z";
    let call = |id: &str| failed_inner(id, "bash", json!({}), "failed");
    write_rows(
        root.path(),
        "a/2026_zulu.jsonl",
        &[script_result("r1", time, json!([call("zulu-only")]))],
    );
    write_rows(
        root.path(),
        "b/2026_alpha.jsonl",
        &[
            script_result("z9", time, json!([call("second-id"), call("first-id")])),
            script_result("a1", time, json!([call("later-record")])),
        ],
    );
    let source = source(Harness::Pi, root.path().to_str().unwrap());
    let document = report(&source, unfiltered(), 20, false);
    assert_eq!(
        call_ids(&document),
        ["second-id", "first-id", "later-record", "zulu-only"]
    );
}

/// A call as the Codex reader gives it: it records the output, and infers the parent.
fn command<'a>(result: Option<&'a str>, failure: Option<&'a str>) -> InnerCall<'a> {
    InnerCall {
        record_id: "42",
        call_id: "exec-garden",
        timestamp: "2026-01-03T09:00:00.000Z",
        tool: "exec_command",
        parent: Some(InnerParent {
            call_id: "call_garden_cat",
            entry_id: "21",
            attribution: ParentAttribution::Inferred,
        }),
        outcome: InnerOutcome::Error,
        arguments: InnerArguments::Recorded(r#"["cat","garden-notes.txt"]"#),
        result,
        failure,
    }
}

#[test]
fn the_result_filter_matches_recorded_output_or_failure_text_each_on_its_own() {
    let range = TimeRange::default();
    for (pattern, result, failure, expected) in [
        ("No such file", Some("cat: No such file"), None, true),
        ("No such file", Some("quiet"), Some("No such file"), true),
        ("No such file", Some("quiet"), None, false),
        ("quietNo", Some("quiet"), Some("No such file"), false),
        ("garden", Some("quiet"), None, false),
        ("quiet", None, None, false),
    ] {
        let regex = parse_regex(pattern).unwrap();
        let filters = Filters {
            result: Some(&regex),
            ..unfiltered()
        };
        assert_eq!(
            matches(&command(result, failure), &range, &filters),
            expected,
            "{pattern} {result:?} {failure:?}"
        );
    }
}

fn typed_row(call: &InnerCall<'_>, filters: &Filters<'_>) -> Value {
    serde_json::to_value(call_row("session", call, filters, false)).unwrap()
}

#[test]
fn a_row_keeps_empty_output_empty_and_unrecorded_values_null() {
    let silent = typed_row(&command(Some(""), None), &unfiltered());
    assert_eq!(silent["result"], "");
    assert_eq!(silent["failure"], Value::Null);
    assert_eq!(
        silent["parent"],
        json!({"call_id": "call_garden_cat", "entry_id": "21", "attribution": "inferred"})
    );
    let search = InnerCall {
        tool: "web.search",
        parent: None,
        outcome: InnerOutcome::Unknown,
        arguments: InnerArguments::Missing,
        ..command(None, None)
    };
    let unrecorded = typed_row(&search, &unfiltered());
    assert_eq!(unrecorded["outcome"], "unknown");
    for key in [
        "parent",
        "arguments",
        "arguments_bytes",
        "result",
        "failure",
    ] {
        assert_eq!(unrecorded.get(key), Some(&Value::Null), "{key}");
    }
}

#[test]
fn a_row_centers_the_output_on_the_result_match() {
    let output = format!("{} SPLINTER {}", "x".repeat(200), "y".repeat(200));
    let failure = format!("head {} tail", "z".repeat(200));
    let regex = parse_regex("splinter").unwrap();
    let filters = Filters {
        result: Some(&regex),
        ..unfiltered()
    };
    let row = typed_row(&command(Some(&output), Some(&failure)), &filters);
    assert_eq!(
        row["result"],
        format!("…{} SPLINTER {}…", "x".repeat(59), "y".repeat(91))
    );
    assert_eq!(
        row["failure"],
        format!("head {}…{} tail", "z".repeat(75), "z".repeat(75))
    );
}

#[test]
fn successful_and_unfinished_outcomes_are_reported_as_pi_recorded_them() {
    let document = report(&pi_nested(), unfiltered(), 20, false);
    for (call_id, outcome) in [
        ("toolu_pi_script_early/1", "ok"),
        ("toolu_pi_script_early/2", "unfinished"),
    ] {
        assert_eq!(row(&document, call_id)["outcome"], outcome);
    }
}

#[test]
fn the_scope_rules_choose_the_sessions_whose_inner_calls_are_listed() {
    let root = tempfile::tempdir().unwrap();
    let session = |id: &str, call: &str| {
        [
            json!({"type": "session", "id": id, "timestamp": "2026-01-03T09:00:00.000Z",
                "cwd": "/project"}),
            script_result(
                "r1",
                "2026-01-03T09:00:01.000Z",
                json!([failed_inner(call, "bash", json!({}), "failed")]),
            ),
        ]
    };
    write_rows(
        root.path(),
        "project/2026_parent.jsonl",
        &session("parent", "from-parent"),
    );
    write_rows(
        root.path(),
        "project/2026_parent/worker/child.jsonl",
        &session("child", "from-child"),
    );
    let source = source(Harness::Pi, root.path().to_str().unwrap());
    let scoped = |scope: Scope| {
        let text = inner_tools(
            &source,
            &scope,
            &TimeRange::default(),
            unfiltered(),
            20,
            false,
            Format::Json,
        )
        .unwrap();
        serde_json::from_str::<Value>(&text).unwrap()
    };
    assert_eq!(call_ids(&scoped(everything())), ["from-parent"]);
    let nested = Scope {
        nested: true,
        ..everything()
    };
    assert_eq!(call_ids(&scoped(nested)), ["from-parent", "from-child"]);
    let child = Scope {
        target: Target::Session("parent/worker/child".into()),
        ..everything()
    };
    assert_eq!(call_ids(&scoped(child)), ["from-child"]);
    let from_inside = Scope {
        active: vec!["parent".into()],
        ..everything()
    };
    let document = scoped(from_inside);
    assert_eq!(document["total"], 0);
    assert_eq!(document["scope"]["active_excluded"], true);
}
