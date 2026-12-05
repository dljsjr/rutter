use std::path::{Path, PathBuf};

use rutter::harness::{Harness, InnerArguments, InnerCall, InnerOutcome};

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
