use std::path::{Path, PathBuf};

use rutter::harness::{
    Harness, InnerArguments, InnerCall, InnerOutcome, InnerParent, ParentAttribution,
};

fn fixture() -> PathBuf {
    Path::new("fixtures/tools/pi-nested/--Users-me-proj-scripts--")
        .join("2026-01-02T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000130.jsonl")
}

fn with_call(id: &str, check: impl FnOnce(InnerCall<'_>)) {
    let mut check = Some(check);
    Harness::Pi
        .read_inner(&fixture(), |call| {
            if call.call_id == id {
                check.take().expect("inner call emitted twice")(call);
            }
        })
        .unwrap();
    assert!(check.is_none(), "missing inner call {id}");
}

#[test]
fn a_successful_pi_inner_call_has_a_recorded_parent_and_no_output() {
    with_call("toolu_pi_script_ok/1", |call| {
        assert_eq!(
            call,
            InnerCall {
                record_id: "s03",
                call_id: "toolu_pi_script_ok/1",
                timestamp: "2026-01-02T09:00:03.000Z",
                tool: "read",
                parent: Some(InnerParent {
                    call_id: "toolu_pi_script_ok",
                    entry_id: "s03",
                    attribution: ParentAttribution::Recorded,
                }),
                outcome: InnerOutcome::Ok,
                arguments: InnerArguments::Recorded(r#"{"path":"dock-log.txt"}"#),
                result: None,
                failure: None,
            }
        );
    });
}

#[test]
fn a_failed_pi_inner_call_keeps_its_error_separate_from_unrecorded_output() {
    with_call("toolu_pi_script_bash/2", |call| {
        assert_eq!(call.outcome, InnerOutcome::Error);
        assert_eq!(call.result, None);
        assert_eq!(
            call.failure,
            Some("grep: berths.txt: No such file or directory\n\n\nCommand exited with code 2")
        );
    });
}

#[test]
fn pi_reports_the_size_of_omitted_arguments() {
    with_call("toolu_pi_script_large/2", |call| {
        assert_eq!(call.arguments, InnerArguments::Omitted { bytes: 9240 });
    });
}

#[test]
fn pi_distinguishes_an_unfinished_call_from_a_failure() {
    with_call("toolu_pi_script_early/2", |call| {
        assert_eq!(call.outcome, InnerOutcome::Unfinished);
        assert_eq!(call.failure, None);
    });
}
