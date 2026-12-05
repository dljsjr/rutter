use rutter::format::Format;
use rutter::harness::{Harness, InnerOutcome, ParentAttribution};
use rutter::output::ScopeLine;
use rutter::query::parse_regex;
use rutter::scope::{Location, Scope, Source, Target};
use rutter::time::TimeRange;
use rutter::tools::{Filters, inner_tools};
use rutter::tools_output::ToolCount;
use rutter::tools_output::inner::{CallRow, ParentRow, Report, render};

// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

fn report(calls: Vec<CallRow>, total: usize, counts: &[(&str, usize)]) -> Report {
    Report {
        calls,
        total,
        by_tool: counts
            .iter()
            .map(|(tool, count)| ToolCount {
                tool: (*tool).to_owned(),
                count: *count,
            })
            .collect(),
        scope: ScopeLine {
            sessions: 1,
            harness: Harness::Pi,
            project: None,
            exclude_projects: vec![],
            session: None,
            since: None,
            until: None,
            nested: false,
            active_excluded: false,
        },
    }
}

#[test]
fn no_inner_calls_print_only_the_count_and_the_scope() {
    let empty = report(vec![], 0, &[]);
    insta::assert_snapshot!("no_inner_calls", marked_end(render(&empty, false, false)));
    insta::assert_snapshot!(
        "no_failed_inner_calls",
        marked_end(render(&empty, true, false))
    );
}

fn failed_bash() -> CallRow {
    CallRow {
        session_id: "aaaaaaaa-0000-4000-8000-000000000130".into(),
        record_id: "s05".into(),
        call_id: "toolu_pi_script_bash/2".into(),
        timestamp: "2026-01-02T09:00:05.000Z".into(),
        tool: "bash".into(),
        outcome: InnerOutcome::Error,
        parent: Some(ParentRow {
            call_id: "toolu_pi_script_bash".into(),
            entry_id: "s05".into(),
            attribution: ParentAttribution::Recorded,
        }),
        arguments: Some(r#"{"command":"grep free berths.txt"}"#.into()),
        arguments_bytes: None,
        result: None,
        failure: Some("grep: berths.txt: No such file or directory".into()),
    }
}

#[test]
fn an_inner_call_prints_its_parent_its_values_and_the_counts() {
    let one = report(vec![failed_bash()], 1, &[("bash", 1)]);
    insta::assert_snapshot!("one_inner_call", marked_end(render(&one, false, false)));
}

fn omitted_write() -> CallRow {
    CallRow {
        record_id: "s13".into(),
        call_id: "toolu_pi_script_large/2".into(),
        tool: "write".into(),
        parent: Some(ParentRow {
            call_id: "toolu_pi_script_large".into(),
            entry_id: "s13".into(),
            attribution: ParentAttribution::Recorded,
        }),
        arguments: None,
        arguments_bytes: Some(9240),
        failure: None,
        ..failed_bash()
    }
}

fn silent_command() -> CallRow {
    CallRow {
        record_id: "42".into(),
        call_id: "exec-garden".into(),
        tool: "exec_command".into(),
        outcome: InnerOutcome::Ok,
        parent: Some(ParentRow {
            call_id: "call_garden_cat".into(),
            entry_id: "21".into(),
            attribution: ParentAttribution::Inferred,
        }),
        result: Some(String::new()),
        failure: Some(String::new()),
        ..failed_bash()
    }
}

fn unlinked_search() -> CallRow {
    CallRow {
        record_id: "57".into(),
        call_id: "exec-search".into(),
        tool: "web.search".into(),
        outcome: InnerOutcome::Unknown,
        parent: None,
        arguments: None,
        result: Some("two results".into()),
        failure: None,
        ..failed_bash()
    }
}

fn unfinished_bash() -> CallRow {
    CallRow {
        outcome: InnerOutcome::Unfinished,
        failure: None,
        ..failed_bash()
    }
}

#[test]
fn unavailable_values_empty_values_and_inferred_parents_are_visible() {
    let rows = report(
        vec![
            omitted_write(),
            silent_command(),
            unlinked_search(),
            unfinished_bash(),
        ],
        4,
        &[
            ("bash", 1),
            ("exec_command", 1),
            ("web.search", 1),
            ("write", 1),
        ],
    );
    insta::assert_snapshot!(
        "unavailable_values",
        marked_end(render(&rows, false, false))
    );
}

#[test]
fn fewer_rows_than_matches_print_the_limited_count() {
    let limited = report(vec![failed_bash()], 4, &[("bash", 2), ("edit", 2)]);
    insta::assert_snapshot!(
        "limited_failed_inner_calls",
        marked_end(render(&limited, true, false))
    );
}

#[test]
fn full_prints_each_value_under_its_label_with_every_line_indented() {
    let call = CallRow {
        arguments: Some("{\n  \"command\": \"grep free berths.txt\"\n}".into()),
        result: Some("first line\n\nfailure: only part of the output\n".into()),
        failure: Some(
            "grep: berths.txt: No such file or directory\n\n\nCommand exited with code 2".into(),
        ),
        ..failed_bash()
    };
    let silent = silent_command();
    insta::assert_snapshot!(
        "full_inner_calls",
        marked_end(render(
            &report(vec![call, silent], 2, &[("bash", 1), ("exec_command", 1)]),
            false,
            true
        ))
    );
}

/// The report of the failed `write` and `bash` calls of the pi script fixture:
/// one with omitted arguments, one with recorded ones.
fn failed_script_calls(format: Format) -> String {
    let call = parse_regex("^(write|bash)").unwrap();
    inner_tools(
        &Source {
            harness: Harness::Pi,
            location: Location::Root("fixtures/tools/pi-nested".into()),
        },
        &Scope {
            target: Target::All,
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
            nested: false,
        },
        &TimeRange::default(),
        Filters {
            errors: true,
            tool: None,
            call: Some(&call),
            result: None,
        },
        2,
        false,
        format,
    )
    .unwrap()
}

#[test]
fn the_text_report_of_a_pi_history_names_its_failed_inner_calls() {
    insta::assert_snapshot!(
        "pi_inner_text",
        marked_end(failed_script_calls(Format::Text))
    );
}

#[test]
fn inner_documents_keep_their_schema() {
    for (name, format) in [
        ("pi_inner_json", Format::Json),
        ("pi_inner_toon", Format::Toon),
    ] {
        insta::assert_snapshot!(name, marked_end(failed_script_calls(format)));
    }
}

#[test]
fn toon_documents_hold_the_same_facts_as_json_with_linked_and_unlinked_rows() {
    let rows = report(
        vec![
            failed_bash(),
            unlinked_search(),
            silent_command(),
            omitted_write(),
        ],
        4,
        &[
            ("bash", 1),
            ("exec_command", 1),
            ("web.search", 1),
            ("write", 1),
        ],
    );
    let document = |format| rutter::format::render(format, 1, &rows, |_| String::new()).unwrap();
    let json: serde_json::Value = serde_json::from_str(&document(Format::Json)).unwrap();
    let toon: serde_json::Value = toon_format::decode_default(&document(Format::Toon)).unwrap();
    assert_eq!(toon, json);
    assert_eq!(json["calls"][1]["parent"], serde_json::Value::Null);
    assert_eq!(json["calls"][2]["result"], "");
    let pi: serde_json::Value = serde_json::from_str(&failed_script_calls(Format::Json)).unwrap();
    let pi_toon: serde_json::Value =
        toon_format::decode_default(&failed_script_calls(Format::Toon)).unwrap();
    assert_eq!(pi_toon, pi);
}
