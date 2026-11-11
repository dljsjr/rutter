use std::path::Path;

use assert_cmd::Command;
use rutter::show::show;
use serde_json::json;

#[test]
fn public_show_returns_the_complete_anchor_without_search_output() {
    assert_eq!(
        show(
            Path::new("fixtures/sessions"),
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a5",
            0,
            0,
        )
        .unwrap(),
        concat!(
            "Session aaaaaaaa-0000-4000-8000-000000000001 around entry a5\n",
            "> 2026-01-01T09:00:05.000Z  entry a5\n",
            "    assistant\n",
            "    Shared orchard ＦＵＬＬＷＩＤＴＨ.\n",
            "    thinking\n",
            "    markerthinking\n",
            "    tool_call\n",
            "    read {\"path\":\"markertoolcall\"}\n\n",
        )
    );
}

fn session(entries: &[serde_json::Value]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("project")).unwrap();
    let lines = entries
        .iter()
        .map(serde_json::Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(root.path().join("project/time_session.jsonl"), lines).unwrap();
    root
}

fn command(root: &Path) -> Command {
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("rutter"));
    command.arg("--dir").arg(root);
    command
}

#[test]
fn search_coordinates_show_complete_multiline_text_with_a_zero_window_without_changing_source() {
    let long_line = "long text 🦊 ".repeat(80);
    let text = format!("  École\r\n\r\n{long_line}\nlighthouse  \n");
    let root = session(&[
        json!({"type":"message","id":"before","message":{"role":"user","content":"before"}}),
        json!({"type":"message","id":"anchor","parentId":"before","timestamp":"time","message":{"role":"assistant","content":text}}),
        json!({"type":"message","id":"after","parentId":"anchor","message":{"role":"user","content":"after"}}),
    ]);
    let file = root.path().join("project/time_session.jsonl");
    let original = std::fs::read(&file).unwrap();
    let search = command(root.path())
        .args(["search", "--keyword", "lighthouse"])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let search = String::from_utf8(search).unwrap();
    let hit = search.lines().next().unwrap();
    let (_, coordinates) = hit.split_once("  session ").unwrap();
    let (session_id, coordinates) = coordinates.split_once("  entry ").unwrap();
    let (entry_id, _) = coordinates.split_once("  score ").unwrap();
    assert_eq!((session_id, entry_id), ("session", "anchor"));
    command(root.path())
        .args([
            "show", session_id, "--around", entry_id, "--before", "0", "--after", "0",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(format!(
            "Session session around entry anchor\n> time  entry anchor\n    assistant\n      École\r\n    \r\n    {long_line}\n    lighthouse  \n\n"
        ));
    assert_eq!(std::fs::read(file).unwrap(), original);
}

fn show_text(root: &Path, anchor: &str, options: &[&str]) -> String {
    let output = command(root)
        .args(["show", "session", "--around", anchor])
        .args(options)
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

fn entry_ids(output: &str) -> Vec<&str> {
    output
        .lines()
        .filter_map(|line| line.split_once("  entry ").map(|(_, id)| id))
        .collect()
}

#[test]
fn default_window_follows_five_conversation_entries_each_way_not_blocks_or_file_order() {
    let entries: Vec<_> = (0_usize..13)
        .rev()
        .map(|index| {
            json!({
                "type":"message",
                "id":format!("e{index}"),
                "parentId":index.checked_sub(1).map(|parent| format!("e{parent}")),
                "timestamp":format!("time-{}", 13 - index),
                "message":{"role":"assistant","content":[
                    {"type":"text","text":format!("first {index}")},
                    {"type":"text","text":format!("second {index}")}
                ]}
            })
        })
        .collect();
    let root = session(&entries);
    let output = show_text(root.path(), "e6", &[]);
    assert_eq!(
        entry_ids(&output),
        [
            "e1", "e2", "e3", "e4", "e5", "e6", "e7", "e8", "e9", "e10", "e11"
        ]
    );
    assert_eq!(output.matches("    assistant\n").count(), 22);
    assert!(output.contains("> time-7  entry e6\n"));
}

#[test]
fn custom_window_skips_metadata_but_keeps_an_empty_anchor() {
    let output = command(Path::new("fixtures/sessions"))
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a10",
            "--before",
            "2",
            "--after",
            "1",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let output = String::from_utf8(output).unwrap();
    assert_eq!(entry_ids(&output), ["a6", "a9", "a10", "a13"]);
    assert!(
        output.contains("> 2026-01-01T09:00:10.000Z  entry a10\n    [No conversation text.]\n\n")
    );
    for excluded in [
        "markercustom\n",
        "markercompaction",
        "markerbranchsummary",
        "markerbash",
        "markersystem",
    ] {
        assert!(!output.contains(excluded), "{output}");
    }
}

#[test]
fn forward_window_reports_sorted_immediate_fork_ids_only_if_more_context_is_needed() {
    let root = session(&[
        json!({"type":"message","id":"anchor","message":{"role":"user","content":"anchor"}}),
        json!({"type":"message","id":"next","parentId":"anchor","message":{"role":"assistant","content":"next"}}),
        json!({"type":"label","id":"fork","parentId":"next"}),
        json!({"type":"message","id":"z","parentId":"fork","message":{"role":"user","content":"never choose this branch"}}),
        json!({"type":"label","id":"a","parentId":"fork"}),
        json!({"type":"message","id":"deep","parentId":"a","message":{"role":"user","content":"never choose this descendant"}}),
    ]);
    let anchor_only = show_text(root.path(), "anchor", &["--before", "0", "--after", "0"]);
    assert_eq!(entry_ids(&anchor_only), ["anchor"]);
    assert!(!anchor_only.contains("Stopped at fork"));
    let completed = show_text(root.path(), "anchor", &["--before", "0", "--after", "1"]);
    assert_eq!(entry_ids(&completed), ["anchor", "next"]);
    assert!(!completed.contains("Stopped at fork"));
    let forked = show_text(root.path(), "anchor", &["--before", "0", "--after", "2"]);
    assert_eq!(entry_ids(&forked), ["anchor", "next"]);
    assert!(forked.ends_with("Stopped at fork fork. Continuations: a, z.\n"));
    assert!(!forked.contains("never choose"));
}

#[test]
fn missing_session_and_anchor_errors_reach_stderr_without_partial_output() {
    let root = session(&[
        json!({"type":"message","id":"anchor","message":{"role":"user","content":"anchor"}}),
    ]);
    for (session_id, anchor_id) in [("missing-session", "anchor"), ("session", "missing-anchor")] {
        let error = show(root.path(), session_id, anchor_id, 0, 0)
            .unwrap_err()
            .to_string();
        assert!(error.contains(session_id), "{error}");
        if session_id == "session" {
            assert!(error.contains(anchor_id), "{error}");
        }
        command(root.path())
            .args([
                "show", session_id, "--around", anchor_id, "--before", "0", "--after", "0",
            ])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!("{error}\n"));
    }
}

#[test]
fn cycles_fail_without_partial_output_but_do_not_fail_completed_windows() {
    use predicates::prelude::*;

    let root = session(&[
        json!({"type":"message","id":"anchor","parentId":"neighbor","message":{"role":"user","content":"anchor"}}),
        json!({"type":"message","id":"neighbor","parentId":"anchor","message":{"role":"assistant","content":"neighbor"}}),
    ]);
    let completed = show_text(root.path(), "anchor", &["--before", "0", "--after", "1"]);
    assert_eq!(entry_ids(&completed), ["anchor", "neighbor"]);
    for (before, after) in [("1", "1"), ("0", "2")] {
        command(root.path())
            .args([
                "show", "session", "--around", "anchor", "--before", before, "--after", after,
            ])
            .assert()
            .code(1)
            .stdout("")
            .stderr(
                predicate::str::contains("cycle")
                    .and(predicate::str::contains("anchor"))
                    .and(predicate::str::contains("neighbor")),
            );
    }
}

#[test]
fn missing_duckdb_is_a_runtime_error_without_stdout() {
    use predicates::prelude::*;

    let empty_path = tempfile::tempdir().unwrap();
    command(Path::new("fixtures/sessions"))
        .env("PATH", empty_path.path())
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a5",
        ])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains("duckdb").and(predicate::str::contains("PATH")));
}

#[cfg(unix)]
#[test]
fn failing_duckdb_keeps_its_diagnostic_on_stderr_and_exits_one() {
    use std::os::unix::fs::PermissionsExt;

    use predicates::prelude::*;

    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("duckdb");
    std::fs::write(
        &program,
        "#!/bin/sh\necho show-duckdb-failure >&2\nexit 9\n",
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    command(Path::new("fixtures/sessions"))
        .env("PATH", directory.path())
        .args([
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a5",
        ])
        .assert()
        .code(1)
        .stdout("")
        .stderr(predicate::str::contains(
            "duckdb failed: show-duckdb-failure",
        ));
}
