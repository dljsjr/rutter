use std::path::{Path, PathBuf};

use rutter::harness::{
    Harness, InnerArguments, InnerCall, InnerOutcome, InnerParent, ParentAttribution,
};

const META: &str = r#"{"timestamp":"2026-12-03T00:14:36.042Z","ordinal":0,"type":"session_meta","payload":{"session_id":"01a00000-0000-7000-8000-000000000001","id":"01a00000-0000-7000-8000-000000000001","timestamp":"2026-12-03T00:14:35.773Z","cwd":"/work/harbor","originator":"codex_exec","cli_version":"0.172.0","base_instructions":{"text":"Base instructions."},"history_mode":"paginated"}}"#;

const COMMAND: &str = r#"{"timestamp":"2026-12-03T00:14:40.500Z","ordinal":20,"type":"event_msg","payload":{"type":"item_completed","thread_id":"01a00000-0000-7000-8000-000000000001","turn_id":"01a00000-0000-7000-8000-0000000000a1","item":{"type":"CommandExecution","id":"exec-00000000-0000-4000-8000-000000000001","process_id":"4201","command":["/bin/zsh","-lc","ls harbor"],"cwd":"file:///work/harbor","parsed_cmd":[],"source":"unified_exec_startup","status":"completed","aggregated_output":"boats.txt\ntides.txt\n","exit_code":0,"duration":{"secs":0,"nanos":2500}},"started_at_ms":1796256880400,"completed_at_ms":1796256880500}}"#;

fn rollout(lines: &[&str]) -> tempfile::NamedTempFile {
    let file = tempfile::Builder::new()
        .prefix("rollout-")
        .suffix(".jsonl")
        .tempfile()
        .unwrap();
    std::fs::write(file.path(), lines.join("\n") + "\n").unwrap();
    file
}

fn only_call(lines: &[&str], check: impl FnOnce(InnerCall<'_>)) {
    let file = rollout(lines);
    let mut check = Some(check);
    Harness::Codex
        .read_inner(file.path(), |call| {
            check.take().expect("more than one inner call")(call);
        })
        .unwrap();
    assert!(check.is_none(), "no inner call");
}

#[test]
fn a_completed_command_is_an_exec_command_call_with_its_recorded_array_and_output() {
    only_call(&[META, COMMAND], |call| {
        assert_eq!(
            call,
            InnerCall {
                record_id: "20",
                call_id: "exec-00000000-0000-4000-8000-000000000001",
                timestamp: "2026-12-03T00:14:40.500Z",
                tool: "exec_command",
                parent: None,
                outcome: InnerOutcome::Ok,
                arguments: InnerArguments::Recorded(r#"["/bin/zsh","-lc","ls harbor"]"#),
                result: Some("boats.txt\ntides.txt\n"),
                failure: None,
            }
        );
    });
}

fn completed(item: &str) -> String {
    format!(
        r#"{{"timestamp":"2026-12-03T00:14:40.500Z","ordinal":20,"type":"event_msg","payload":{{"type":"item_completed","thread_id":"01a00000-0000-7000-8000-000000000001","turn_id":"01a00000-0000-7000-8000-0000000000a1","item":{item},"started_at_ms":1796256880400,"completed_at_ms":1796256880500}}}}"#
    )
}

fn only_item(item: &str, check: impl FnOnce(InnerCall<'_>)) {
    only_call(&[META, &completed(item)], check);
}

#[test]
fn a_failed_command_is_an_error_whose_output_is_the_result_and_not_the_failure() {
    only_item(
        r#"{"type":"CommandExecution","id":"exec-1","command":["/bin/zsh","-lc","cat notes"],"status":"failed","aggregated_output":"cat: notes: No such file or directory\n","exit_code":1}"#,
        |call| {
            assert_eq!(call.outcome, InnerOutcome::Error);
            assert_eq!(call.result, Some("cat: notes: No such file or directory\n"));
            assert_eq!(call.failure, None);
        },
    );
}

#[test]
fn a_declined_command_is_an_error() {
    only_item(
        r#"{"type":"CommandExecution","id":"exec-1","command":["/bin/zsh","-lc","rm notes"],"status":"declined"}"#,
        |call| assert_eq!(call.outcome, InnerOutcome::Error),
    );
}

fn fixture(day_and_file: &str) -> PathBuf {
    Path::new("fixtures/codex/sessions/2026/11").join(day_and_file)
}

const DIRECT: &str = "24/rollout-2026-11-24T09-30-00-01a20e2d-9cc0-7000-8000-000000000013.jsonl";

fn call_ids(path: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    Harness::Codex
        .read_inner(path, |call| ids.push(call.call_id.to_owned()))
        .unwrap();
    ids
}

#[test]
fn items_with_the_ids_of_direct_calls_are_not_inner_calls() {
    assert_eq!(call_ids(&fixture(DIRECT)), [""; 0]);
}

#[test]
fn a_command_without_recorded_output_differs_from_one_with_empty_output() {
    only_item(
        r#"{"type":"CommandExecution","id":"exec-1","command":["true"],"status":"completed"}"#,
        |call| assert_eq!(call.result, None),
    );
    only_item(
        r#"{"type":"CommandExecution","id":"exec-1","command":["true"],"status":"completed","aggregated_output":""}"#,
        |call| assert_eq!(call.result, Some("")),
    );
}

#[test]
fn a_record_without_an_ordinal_is_named_by_its_line_number() {
    let command = completed(
        r#"{"type":"CommandExecution","id":"exec-1","command":["true"],"status":"completed"}"#,
    )
    .replace(r#""ordinal":20,"#, "");
    only_call(&[META, &command], |call| assert_eq!(call.record_id, "2"));
}

const TURN: &str = "01a00000-0000-7000-8000-0000000000a1";

/// The time `ms` milliseconds after 2026-12-03T00:14:40Z, as a line writes it.
fn time(ms: u64) -> String {
    format!("2026-12-03T00:14:{:02}.{:03}Z", 40 + ms / 1000, ms % 1000)
}

/// The same time as `time`, as an item event writes it.
fn epoch_ms(ms: u64) -> u64 {
    1_796_256_880_000 + ms
}

fn line(ordinal: u32, ms: u64, kind: &str, payload: String) -> String {
    format!(
        r#"{{"timestamp":"{}","ordinal":{ordinal},"type":"{kind}","payload":{payload}}}"#,
        time(ms)
    )
}

fn turn_started(ordinal: u32, ms: u64, turn: &str) -> String {
    let payload = format!(r#"{{"type":"task_started","turn_id":"{turn}"}}"#);
    line(ordinal, ms, "event_msg", payload)
}

fn exec_call(ordinal: u32, ms: u64, id: &str) -> String {
    let payload = format!(
        r#"{{"type":"custom_tool_call","status":"completed","call_id":"{id}","name":"exec","input":"text(1)\n"}}"#
    );
    line(ordinal, ms, "response_item", payload)
}

fn exec_output(ordinal: u32, ms: u64, id: &str) -> String {
    let payload = format!(
        r#"{{"type":"custom_tool_call_output","call_id":"{id}","output":"Script completed\n"}}"#
    );
    line(ordinal, ms, "response_item", payload)
}

fn command(ordinal: u32, ms: u64, turn: &str, started: u64) -> String {
    let payload = format!(
        r#"{{"type":"item_completed","turn_id":"{turn}","item":{{"type":"CommandExecution","id":"exec-1","command":["true"],"status":"completed"}},"started_at_ms":{},"completed_at_ms":{}}}"#,
        epoch_ms(started),
        epoch_ms(ms)
    );
    line(ordinal, ms, "event_msg", payload)
}

/// The script call and the entry that the only inner call is linked to.
fn parent_of(lines: &[&String]) -> Option<(String, String)> {
    let lines: Vec<&str> = std::iter::once(META)
        .chain(lines.iter().map(|line| line.as_str()))
        .collect();
    let mut found = None;
    only_call(&lines, |call| {
        found = call.parent.map(|parent| {
            assert_eq!(parent.attribution, ParentAttribution::Inferred);
            (parent.call_id.to_owned(), parent.entry_id.to_owned())
        });
    });
    found
}

fn linked(call_id: &str, entry_id: &str) -> Option<(String, String)> {
    Some((call_id.to_owned(), entry_id.to_owned()))
}

#[test]
fn a_command_that_starts_during_an_exec_call_has_it_as_inferred_parent() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &command(3, 500, TURN, 200),
        &exec_output(4, 600, "call_a"),
    ]);
    assert_eq!(parent, linked("call_a", "2"));
}

#[test]
fn a_command_that_starts_after_the_first_output_of_an_exec_call_has_no_parent() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &exec_output(3, 300, "call_a"),
        &command(4, 500, TURN, 400),
    ]);
    assert_eq!(parent, None);
}

#[test]
fn a_command_that_starts_while_two_exec_calls_run_has_no_parent() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &exec_call(3, 150, "call_b"),
        &command(4, 500, TURN, 200),
        &exec_output(5, 600, "call_a"),
        &exec_output(6, 700, "call_b"),
    ]);
    assert_eq!(parent, None);
}

const NEXT_TURN: &str = "01a00000-0000-7000-8000-0000000000a2";

#[test]
fn a_command_is_not_linked_to_an_exec_call_of_another_turn() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &turn_started(3, 200, NEXT_TURN),
        &command(4, 500, NEXT_TURN, 400),
    ]);
    assert_eq!(parent, None);
}

fn turn_ended(ordinal: u32, ms: u64, kind: &str, turn: &str) -> String {
    let payload = format!(r#"{{"type":"{kind}","turn_id":"{turn}"}}"#);
    line(ordinal, ms, "event_msg", payload)
}

#[test]
fn an_exec_call_without_output_stops_at_the_end_of_its_turn() {
    for end in ["task_complete", "turn_aborted"] {
        let parent = parent_of(&[
            &turn_started(1, 0, TURN),
            &exec_call(2, 100, "call_a"),
            &turn_ended(3, 300, end, TURN),
            &command(4, 500, TURN, 400),
        ]);
        assert_eq!(parent, None, "{end}");
    }
}

#[test]
fn only_the_first_output_of_an_exec_call_ends_it() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &exec_output(3, 200, "call_a"),
        &exec_output(4, 600, "call_a"),
        &command(5, 700, TURN, 400),
    ]);
    assert_eq!(parent, None);
}

#[test]
fn a_command_written_during_a_later_turn_is_linked_by_its_start_and_its_own_turn() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &exec_output(3, 200, "call_a"),
        &turn_ended(4, 250, "task_complete", TURN),
        &turn_started(5, 300, NEXT_TURN),
        &exec_call(6, 400, "call_b"),
        &command(7, 500, TURN, 150),
        &exec_output(8, 600, "call_b"),
    ]);
    assert_eq!(parent, linked("call_a", "2"));
}

#[test]
fn a_command_that_starts_during_an_exec_call_that_still_runs_is_linked_to_it() {
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &command(3, 500, TURN, 200),
    ]);
    assert_eq!(parent, linked("call_a", "2"));
}

#[test]
fn the_interval_of_an_exec_call_includes_its_call_and_its_end() {
    for started in [100, 300] {
        let parent = parent_of(&[
            &turn_started(1, 0, TURN),
            &exec_call(2, 100, "call_a"),
            &exec_output(3, 300, "call_a"),
            &command(4, 500, TURN, started),
        ]);
        assert_eq!(parent, linked("call_a", "2"), "{started}");
    }
}

#[test]
fn a_command_without_a_readable_start_time_has_no_parent() {
    let command = command(3, 500, TURN, 200);
    for start in [r#""started_at_ms":"soon","#, ""] {
        let unreadable = command.replace(&format!(r#""started_at_ms":{},"#, epoch_ms(200)), start);
        assert_ne!(unreadable, command);
        let parent = parent_of(&[
            &turn_started(1, 0, TURN),
            &exec_call(2, 100, "call_a"),
            &unreadable,
        ]);
        assert_eq!(parent, None, "{start}");
    }
}

#[test]
fn a_call_other_than_exec_does_not_link_commands() {
    let wait = exec_call(2, 100, "call_a").replace(r#""name":"exec""#, r#""name":"wait""#);
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &wait,
        &command(3, 500, TURN, 200),
    ]);
    assert_eq!(parent, None);
}

const CODE_MODE: &str = "24/rollout-2026-11-24T09-00-00-01a20e12-2580-7000-8000-000000000012.jsonl";
const LATE: &str = "25/rollout-2026-11-25T10-00-00-01a2136f-7000-7000-8000-000000000014.jsonl";

fn fixture_call(file: &str, id: &str, check: impl FnOnce(InnerCall<'_>)) {
    let mut check = Some(check);
    Harness::Codex
        .read_inner(&fixture(file), |call| {
            if call.call_id == id {
                check.take().expect("inner call emitted twice")(call);
            }
        })
        .unwrap();
    assert!(check.is_none(), "missing inner call {id}");
}

#[test]
fn the_failed_command_of_a_code_mode_session_is_linked_to_its_script() {
    fixture_call(
        CODE_MODE,
        "exec-0e86a002-0000-4000-8000-000000000002",
        |call| {
            assert_eq!(
                call,
                InnerCall {
                    record_id: "23",
                    call_id: "exec-0e86a002-0000-4000-8000-000000000002",
                    timestamp: "2026-11-24T15:00:05.478Z",
                    tool: "exec_command",
                    parent: Some(InnerParent {
                        call_id: "call_garden_cat",
                        entry_id: "21",
                        attribution: ParentAttribution::Inferred,
                    }),
                    outcome: InnerOutcome::Error,
                    arguments: InnerArguments::Recorded(
                        r#"["/bin/zsh","-lc","cat garden-notes.txt"]"#
                    ),
                    result: Some("cat: garden-notes.txt: No such file or directory\n"),
                    failure: None,
                }
            );
        },
    );
}

#[test]
fn the_command_that_ends_after_the_interrupted_turn_is_linked_to_the_script_that_started_it() {
    fixture_call(LATE, "exec-0e86a00e-0000-4000-8000-000000000014", |call| {
        assert_eq!(call.record_id, "53");
        assert_eq!(call.timestamp, "2026-11-25T16:01:29.947Z");
        assert_eq!(
            call.parent,
            Some(InnerParent {
                call_id: "call_sprinkler",
                entry_id: "24",
                attribution: ParentAttribution::Inferred,
            })
        );
    });
}

#[test]
fn an_item_of_a_type_without_inner_calls_gives_none() {
    let item = completed(r#"{"type":"DynamicToolCall","id":"exec-1","status":"completed"}"#);
    assert_eq!(call_ids(rollout(&[META, &item]).path()), [""; 0]);
}

#[test]
fn a_file_change_is_an_apply_patch_call_with_its_changes_and_what_it_printed() {
    only_item(
        r#"{"type":"FileChange","id":"exec-1","changes":{"/work/harbor/tide.txt":{"type":"add","content":"high\n"}},"status":"completed","stdout":"Success. Updated the following files:\nA tide.txt\n","stderr":""}"#,
        |call| {
            assert_eq!(call.tool, "apply_patch");
            assert_eq!(
                call.arguments,
                InnerArguments::Recorded(
                    r#"{"/work/harbor/tide.txt":{"type":"add","content":"high\n"}}"#
                )
            );
            assert_eq!(call.outcome, InnerOutcome::Ok);
            assert_eq!(
                call.result,
                Some("Success. Updated the following files:\nA tide.txt\n")
            );
            assert_eq!(call.failure, None);
        },
    );
}

fn file_change(streams: &str, check: impl FnOnce(InnerCall<'_>)) {
    only_item(
        &format!(r#"{{"type":"FileChange","id":"exec-1","changes":{{}}{streams}}}"#),
        check,
    );
}

#[test]
fn a_file_change_keeps_both_streams_that_hold_text() {
    file_change(
        r#","stdout":"Updated tide.txt\n","stderr":"Failed to write notes.txt\n""#,
        |call| {
            assert_eq!(
                call.result,
                Some("Updated tide.txt\nFailed to write notes.txt\n")
            );
        },
    );
}

#[test]
fn a_stream_without_a_final_line_break_does_not_run_into_the_next() {
    file_change(
        r#","stdout":"Updated tide.txt","stderr":"Failed to write notes.txt""#,
        |call| {
            assert_eq!(
                call.result,
                Some("Updated tide.txt\nFailed to write notes.txt")
            );
        },
    );
}

#[test]
fn a_file_change_with_empty_streams_differs_from_one_without_streams() {
    for streams in [
        r#","stdout":"","stderr":"""#,
        r#","stdout":"""#,
        r#","stderr":"""#,
    ] {
        file_change(streams, |call| {
            assert_eq!(call.result, Some(""), "{streams}")
        });
    }
    file_change("", |call| assert_eq!(call.result, None));
}

#[test]
fn a_file_change_keeps_the_one_stream_that_holds_text() {
    for streams in [
        r#","stdout":"","stderr":"Denied.""#,
        r#","stderr":"Denied.""#,
        r#","stdout":"Denied.","stderr":"""#,
        r#","stdout":"Denied.""#,
    ] {
        file_change(streams, |call| {
            assert_eq!(call.result, Some("Denied."), "{streams}")
        });
    }
}

#[test]
fn a_failed_file_change_is_an_error_without_separate_failure_text() {
    file_change(
        r#","status":"failed","stdout":"","stderr":"Denied.""#,
        |call| {
            assert_eq!(call.outcome, InnerOutcome::Error);
            assert_eq!(call.failure, None);
        },
    );
}

#[test]
fn an_mcp_call_is_named_by_server_and_tool_with_its_recorded_arguments_and_result() {
    fixture_call(
        CODE_MODE,
        "exec-0e86a004-0000-4000-8000-000000000004",
        |call| {
            assert_eq!(
                call,
                InnerCall {
                    record_id: "37",
                    call_id: "exec-0e86a004-0000-4000-8000-000000000004",
                    timestamp: "2026-11-24T15:00:12.521Z",
                    tool: "garden_notes.count",
                    parent: Some(InnerParent {
                        call_id: "call_garden_mcp",
                        entry_id: "35",
                        attribution: ParentAttribution::Inferred,
                    }),
                    outcome: InnerOutcome::Ok,
                    arguments: InnerArguments::Recorded(r#"{"bed":"north"}"#),
                    result: Some(
                        r#"{"content":[{"type":"text","text":"12"}],"structuredContent":{"count":12},"isError":false}"#
                    ),
                    failure: None,
                }
            );
        },
    );
}

#[test]
fn the_recorded_error_message_of_an_mcp_call_is_its_failure_text() {
    only_item(
        r#"{"type":"McpToolCall","id":"exec-1","server":"garden","tool":"count","arguments":{},"status":"failed","error":{"message":"The garden server timed out."}}"#,
        |call| {
            assert_eq!(call.outcome, InnerOutcome::Error);
            assert_eq!(call.failure, Some("The garden server timed out."));
            assert_eq!(call.result, None);
        },
    );
}

#[test]
fn an_mcp_result_marked_as_an_error_is_an_error_without_a_recorded_failure_message() {
    only_item(
        r#"{"type":"McpToolCall","id":"exec-1","server":"garden","tool":"count","arguments":{},"status":"completed","result":{"content":[{"type":"text","text":"No such bed."}],"isError":true}}"#,
        |call| {
            assert_eq!(call.outcome, InnerOutcome::Error);
            assert_eq!(
                call.result,
                Some(r#"{"content":[{"type":"text","text":"No such bed."}],"isError":true}"#)
            );
            assert_eq!(call.failure, None);
        },
    );
}

#[test]
fn an_mcp_call_can_record_neither_arguments_nor_result() {
    only_item(
        r#"{"type":"McpToolCall","id":"exec-1","server":"garden","tool":"count","status":"completed","result":null}"#,
        |call| {
            assert_eq!(call.arguments, InnerArguments::Missing);
            assert_eq!(call.result, None);
        },
    );
}

#[test]
fn an_mcp_item_without_a_server_or_a_tool_gives_no_inner_call() {
    for names in [r#""server":"garden""#, r#""tool":"count""#] {
        let item = completed(&format!(
            r#"{{"type":"McpToolCall","id":"exec-1",{names},"status":"completed"}}"#
        ));
        assert_eq!(call_ids(rollout(&[META, &item]).path()), [""; 0], "{names}");
    }
}

#[test]
fn a_web_search_is_a_call_with_its_recorded_action_and_results_and_an_unknown_outcome() {
    fixture_call(
        CODE_MODE,
        "exec-0e86a003-0000-4000-8000-000000000003",
        |call| {
            assert_eq!(
                call,
                InnerCall {
                    record_id: "32",
                    call_id: "exec-0e86a003-0000-4000-8000-000000000003",
                    timestamp: "2026-11-24T15:00:10.125Z",
                    tool: "web.search",
                    parent: Some(InnerParent {
                        call_id: "call_tide_search",
                        entry_id: "30",
                        attribution: ParentAttribution::Inferred,
                    }),
                    outcome: InnerOutcome::Unknown,
                    arguments: InnerArguments::Recorded(
                        r#"{"type":"search","query":"harbor tide tables","queries":null}"#
                    ),
                    result: Some(
                        r#"[{"type":"text_result","domain":"tides.example","ref_id":"turn0search0","snippet":"Harbor tide tables for the week.","title":"Harbor tides","url":"https://tides.example/harbor"}]"#
                    ),
                    failure: None,
                }
            );
        },
    );
}

#[test]
fn an_extension_item_of_another_kind_gives_no_inner_call() {
    let item = completed(r#"{"type":"Extension","kind":"image.view","id":"exec-1","action":{}}"#);
    assert_eq!(call_ids(rollout(&[META, &item]).path()), [""; 0]);
}

const LEGACY: &str = "26/rollout-2026-11-26T08-00-00-01a21827-ef00-7000-8000-000000000016.jsonl";

#[test]
fn the_older_dialect_records_no_inner_calls() {
    assert_eq!(call_ids(&fixture(LEGACY)), [""; 0]);
}

#[test]
fn a_command_without_a_turn_has_no_parent() {
    let command = command(3, 500, TURN, 200);
    let unplaced = command.replace(&format!(r#""turn_id":"{TURN}","#), "");
    assert_ne!(unplaced, command);
    let parent = parent_of(&[
        &turn_started(1, 0, TURN),
        &exec_call(2, 100, "call_a"),
        &unplaced,
    ]);
    assert_eq!(parent, None);
}
