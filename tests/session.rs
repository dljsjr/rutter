use rutter::block::Kind;
use rutter::context::{Boundary, ContextBlock, ContextEntry, ContextWindow, Fork};
use rutter::error::Error;
use rutter::scope::{Location, Source};
use std::path::Path;

fn context(
    root: &std::path::Path,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
) -> Result<ContextWindow, Error> {
    rutter::session::context(
        &Source {
            harness: rutter::harness::Harness::Pi,
            location: Location::Root(root.to_path_buf()),
        },
        session_id,
        anchor_id,
        before,
        after,
        &Kind::ALL,
    )
}

fn assert_entry_not_found(error: Error, session: &str, entry: &str) {
    assert!(
        matches!(
            &error,
            Error::EntryNotFound { session_id, entry_id } if session_id == session && entry_id == entry
        ),
        "{error:?}"
    );
}

fn assert_session_not_found(error: Error, session: &str, source: &Path) {
    assert!(
        matches!(
            &error,
            Error::SessionNotFoundUnder { session_id, path } if session_id == session && path == source
        ),
        "{error:?}"
    );
}

fn session(lines: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("project")).unwrap();
    std::fs::write(root.path().join("project/time_session.jsonl"), lines).unwrap();
    root
}

#[test]
fn image_blocks_with_text_fields_never_become_conversation_text() {
    for (role, kind) in [
        ("user", Kind::User),
        ("assistant", Kind::Assistant),
        ("toolResult", Kind::ToolResult),
        ("custom_message", Kind::CustomMessage),
    ] {
        let content = serde_json::json!([
            {"type":"image","text":"hidden image text","data":"opaque image"},
            {"type":"text","text":"visible"}
        ]);
        let entry = if role == "custom_message" {
            serde_json::json!({"type":"custom_message","id":"anchor","timestamp":"2026-01-01T09:00:00.000Z","content":content})
        } else {
            serde_json::json!({"type":"message","id":"anchor","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":role,"content":content}})
        };
        let root = session(&entry.to_string());
        assert_eq!(
            context(root.path(), "session", "anchor", 0, 0)
                .unwrap()
                .entries[0]
                .blocks,
            [ContextBlock {
                kind,
                text: "visible".into(),
            }],
            "{role}"
        );
    }
}

#[cfg(unix)]
#[test]
fn unrelated_session_files_are_not_read() {
    use std::os::unix::fs::PermissionsExt;

    let root = session(
        r#"{"type":"message","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}"#,
    );
    let unrelated = root.path().join("project/time_unrelated.jsonl");
    std::fs::write(
        &unrelated,
        r#"{"type":"message","id":"other","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"other"}}"#,
    )
    .unwrap();
    std::fs::set_permissions(&unrelated, std::fs::Permissions::from_mode(0o0)).unwrap();
    let window = context(root.path(), "session", "a", 0, 0).unwrap();
    assert_eq!(window.entries[0].blocks[0].text, "anchor");
}

#[test]
fn empty_anchor_is_kept_once_between_its_conversation_neighbors() {
    let root = session(concat!(
        r#"{"type":"message","id":"before","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"before"}}"#,
        "\n",
        r#"{"type":"custom","id":"a","parentId":"before","timestamp":"2026-01-01T09:00:01.000Z","data":"secret"}"#,
        "\n",
        r#"{"type":"custom_message","id":"after","parentId":"a","timestamp":"2026-01-01T09:00:02.000Z","content":"after"}"#,
        "\n",
    ));
    let window = context(root.path(), "session", "a", 1, 1).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["before", "a", "after"]
    );
    assert!(window.entries[1].blocks.is_empty());
}

#[test]
fn stored_entries_cannot_expose_message_shaped_payloads() {
    let root = session(
        r#"{"type":"custom","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"stored secret"}}"#,
    );
    assert!(
        context(root.path(), "session", "a", 0, 0).unwrap().entries[0]
            .blocks
            .is_empty()
    );
}

#[test]
fn malformed_json_lines_are_skipped_without_breaking_linked_context() {
    let root = session(concat!(
        r#"{"type":"message","id":"old","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"before"}}"#,
        "\n",
        r#"{"type":"message","id":"cut"#,
        "\n",
        r#"{"type":"message","id":"a","parentId":"old","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"assistant","content":"anchor"}}"#,
        "\n",
        r#"{"type":"message","id":"cutoff"#,
    ));
    assert_eq!(
        context(root.path(), "session", "a", 1, 1)
            .unwrap()
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["old", "a"]
    );
    assert_entry_not_found(
        context(root.path(), "session", "cut", 0, 0).unwrap_err(),
        "session",
        "cut",
    );
}

#[test]
fn quotes_in_paths_session_ids_and_entry_ids_remain_literal() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("session's root");
    std::fs::create_dir_all(root.join("project's directory")).unwrap();
    let session_id = "session' OR '1'='1";
    let anchor_id = "anchor' OR '1'='1";
    let lines = [
        serde_json::json!({"type":"message","id":"parent'quoted","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"before"}}),
        serde_json::json!({"type":"message","id":anchor_id,"parentId":"parent'quoted","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"anchor"}}),
        serde_json::json!({"type":"message","id":"next'quoted","parentId":anchor_id,"timestamp":"2026-01-01T09:00:02.000Z","message":{"role":"user","content":"after"}}),
    ].into_iter().map(|line| line.to_string()).collect::<Vec<_>>().join("\n");
    std::fs::write(
        root.join("project's directory")
            .join(format!("time_{session_id}.jsonl")),
        lines,
    )
    .unwrap();
    let window = context(&root, session_id, anchor_id, 1, 1).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["parent'quoted", anchor_id, "next'quoted"]
    );
    assert_eq!(window.session_id, session_id);
}

#[test]
fn discovery_uses_complete_filename_ids_and_ignores_root_and_subagent_files() {
    let root = session(r#"{"type":"label","id":"a","timestamp":"2026-01-01T09:00:00.000Z"}"#);
    let nested = root.path().join("project/subagents/worker");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(
        nested.join("time_session.jsonl"),
        r#"{"type":"label","id":"other","timestamp":"2026-01-01T09:00:00.000Z"}"#,
    )
    .unwrap();
    std::fs::write(
        root.path().join("time_session.jsonl"),
        r#"{"type":"label","id":"other","timestamp":"2026-01-01T09:00:00.000Z"}"#,
    )
    .unwrap();
    assert_eq!(
        context(root.path(), "session", "a", 0, 0).unwrap().entries[0].id,
        "a"
    );
    for id in ["sess", "time_session", "project/time_session.jsonl"] {
        let error = context(root.path(), id, "a", 0, 0).unwrap_err();
        assert_session_not_found(error, id, root.path());
    }
    std::fs::rename(
        root.path().join("project/time_session.jsonl"),
        root.path().join("project/whole-name.jsonl"),
    )
    .unwrap();
    assert_eq!(
        context(root.path(), "whole-name", "a", 0, 0)
            .unwrap()
            .session_id,
        "whole-name"
    );
}

#[test]
fn tool_calls_keep_empty_arguments_and_use_name_alone_for_absent_or_null_arguments() {
    let root = session(
        r#"{"type":"message","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"assistant","content":[{"type":"toolCall","name":"empty","arguments":{}},{"type":"toolCall","name":"missing"},{"type":"toolCall","name":"null","arguments":null}]}}"#,
    );
    let window = context(root.path(), "session", "a", 0, 0).unwrap();
    assert_eq!(
        window.entries[0]
            .blocks
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>(),
        ["empty {}", "missing", "null"]
    );
}

#[test]
fn missing_root_reports_the_requested_session_as_not_found() {
    let root = tempfile::tempdir().unwrap();
    let absent = root.path().join("absent");
    let error = context(&absent, "requested-session", "a", 0, 0).unwrap_err();
    assert_session_not_found(error, "requested-session", &absent);
}

#[test]
fn session_header_does_not_enter_the_tree() {
    let root = session(concat!(
        r#"{"type":"session","id":"header","parentId":"a","timestamp":"2026-01-01T09:00:00.000Z"}"#,
        "\n",
        r#"{"type":"message","id":"a","parentId":"header","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"anchor"}}"#,
        "\n",
    ));
    assert_entry_not_found(
        context(root.path(), "session", "header", 0, 0).unwrap_err(),
        "session",
        "header",
    );
    let window = context(root.path(), "session", "a", 1, 1).unwrap();
    assert_eq!(window.entries.len(), 1);
    assert_eq!(window.fork, None);
}

#[test]
fn matching_session_files_are_an_error_instead_of_choosing_one() {
    let root = session(r#"{"type":"label","id":"a","timestamp":"2026-01-01T09:00:00.000Z"}"#);
    let other = root.path().join("other-project");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(
        other.join("other-time_session.jsonl"),
        r#"{"type":"label","id":"a","timestamp":"2026-01-01T09:00:00.000Z"}"#,
    )
    .unwrap();
    let error = context(root.path(), "session", "a", 0, 0).unwrap_err();
    let first = root.path().join("other-project/other-time_session.jsonl");
    let second = root.path().join("project/time_session.jsonl");
    assert!(
        matches!(
            &error,
            Error::AmbiguousSession { session_id, paths }
                if session_id == "session" && *paths == [first, second]
        ),
        "{error:?}"
    );
}

#[test]
fn null_or_missing_parents_and_leaves_stop_short_windows() {
    for parent in [serde_json::Value::Null, serde_json::json!("not-present")] {
        let root = session(&serde_json::json!({"type":"message","id":"a","parentId":parent,"timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}).to_string());
        let window = context(root.path(), "session", "a", usize::MAX, usize::MAX).unwrap();
        assert_eq!(window.entries.len(), 1);
        assert_eq!(window.entries[0].id, "a");
        assert_eq!(window.fork, None);
    }
}

#[test]
fn metadata_fork_is_reported_only_when_more_forward_context_is_needed() {
    let root = session(concat!(
        r#"{"type":"message","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}"#,
        "\n",
        r#"{"type":"message","id":"next","parentId":"a","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"next"}}"#,
        "\n",
        r#"{"type":"label","id":"fork","parentId":"next","timestamp":"2026-01-01T09:00:02.000Z","label":"hidden"}"#,
        "\n",
        r#"{"type":"label","id":"z","parentId":"fork","timestamp":"2026-01-01T09:00:03.000Z","label":"hidden"}"#,
        "\n",
        r#"{"type":"label","id":"b","parentId":"fork","timestamp":"2026-01-01T09:00:04.000Z","label":"hidden"}"#,
        "\n",
    ));
    assert_eq!(
        context(root.path(), "session", "a", 0, 1).unwrap().fork,
        None
    );
    let window = context(root.path(), "session", "a", 0, 2).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "next"]
    );
    assert_eq!(
        window.fork,
        Some(Fork {
            entry_id: "fork".into(),
            children: vec!["b".into(), "z".into()]
        })
    );
    assert_eq!(
        context(root.path(), "session", "fork", 0, 0).unwrap().fork,
        None
    );
}

#[test]
fn forward_traversal_skips_metadata_and_empty_entries_without_spending_count() {
    let root = session(concat!(
        r#"{"type":"message","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}"#,
        "\n",
        r#"{"type":"custom","id":"state","parentId":"a","timestamp":"2026-01-01T09:00:01.000Z","data":"secret"}"#,
        "\n",
        r#"{"type":"compaction","id":"summary","parentId":"state","timestamp":"2026-01-01T09:00:02.000Z","summary":"secret"}"#,
        "\n",
        r#"{"type":"message","id":"empty","parentId":"summary","timestamp":"2026-01-01T09:00:03.000Z","message":{"role":"assistant","content":[]}}"#,
        "\n",
        r#"{"type":"message","id":"next","parentId":"empty","timestamp":"2026-01-01T09:00:04.000Z","message":{"role":"assistant","content":[{"type":"text","text":"first"},{"type":"text","text":"second"}]}}"#,
        "\n",
        r#"{"type":"message","id":"last","parentId":"next","timestamp":"2026-01-01T09:00:05.000Z","message":{"role":"user","content":"last"}}"#,
        "\n",
    ));
    let window = context(root.path(), "session", "a", 0, 1).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["a", "summary", "next"]
    );
    assert_eq!(window.entries[2].blocks.len(), 2);
}

fn boundary_session() -> tempfile::TempDir {
    session(concat!(
        r#"{"type":"message","id":"older","timestamp":"t1","message":{"role":"user","content":"too far"}}"#,
        "\n",
        r#"{"type":"compaction","id":"far","parentId":"older","timestamp":"t2","summary":"secret","firstKeptEntryId":"older"}"#,
        "\n",
        r#"{"type":"message","id":"old","parentId":"far","timestamp":"t3","message":{"role":"user","content":"old"}}"#,
        "\n",
        r#"{"type":"compaction","id":"kept","parentId":"old","timestamp":"t4","summary":"secret","firstKeptEntryId":"old"}"#,
        "\n",
        r#"{"type":"branch_summary","id":"branch","parentId":"kept","timestamp":"t5","summary":"secret","fromId":"old"}"#,
        "\n",
        r#"{"type":"message","id":"a","parentId":"branch","timestamp":"t6","message":{"role":"assistant","content":"anchor"}}"#,
        "\n",
        r#"{"type":"compaction","id":"none","parentId":"a","timestamp":"t7","summary":"secret","firstKeptEntryId":"none"}"#,
        "\n",
        r#"{"type":"message","id":"next","parentId":"none","timestamp":"t8","message":{"role":"user","content":"next"}}"#,
        "\n",
        r#"{"type":"compaction","id":"late","parentId":"next","timestamp":"t9","summary":"secret","firstKeptEntryId":"next"}"#,
        "\n",
    ))
}

fn ids_and_boundaries(window: &ContextWindow) -> Vec<(&str, Option<&Boundary>)> {
    window
        .entries
        .iter()
        .map(|entry| (entry.id.as_str(), entry.boundary.as_ref()))
        .collect()
}

#[test]
fn boundary_entries_are_shown_without_spending_either_count() {
    let root = boundary_session();
    let window = context(root.path(), "session", "a", 1, 1).unwrap();
    let kept = Boundary::Compaction {
        first_kept: Some("old".into()),
    };
    let none = Boundary::Compaction { first_kept: None };
    assert_eq!(
        ids_and_boundaries(&window),
        [
            ("old", None),
            ("kept", Some(&kept)),
            ("branch", Some(&Boundary::BranchSummary)),
            ("a", None),
            ("none", Some(&none)),
            ("next", None),
        ]
    );
    assert!(window.entries[1].blocks.is_empty());
}

#[test]
fn a_boundary_anchor_keeps_its_boundary() {
    let root = boundary_session();
    for (anchor, boundary) in [
        (
            "kept",
            Boundary::Compaction {
                first_kept: Some("old".into()),
            },
        ),
        ("none", Boundary::Compaction { first_kept: None }),
        ("branch", Boundary::BranchSummary),
    ] {
        let window = context(root.path(), "session", anchor, 0, 0).unwrap();
        assert_eq!(
            ids_and_boundaries(&window),
            [(anchor, Some(&boundary))],
            "{anchor}"
        );
    }
}

#[test]
fn a_kind_selection_does_not_hide_boundaries() {
    let root = boundary_session();
    let window = rutter::session::context(
        &Source {
            harness: rutter::harness::Harness::Pi,
            location: Location::Root(root.path().to_path_buf()),
        },
        "session",
        "a",
        1,
        1,
        &[Kind::User],
    )
    .unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        ["old", "kept", "branch", "a", "none", "next"]
    );
    assert!(window.entries[3].blocks.is_empty());
}

#[test]
fn missing_anchor_error_names_both_entry_and_session() {
    let root = session(
        r#"{"type":"message","id":"present","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"text"}}"#,
    );
    let error = context(root.path(), "session", "missing-entry", 0, 0).unwrap_err();
    assert_entry_not_found(error, "session", "missing-entry");
}

#[test]
fn forward_fork_stops_with_sorted_immediate_children_instead_of_a_branch() {
    let root = session(concat!(
        r#"{"type":"message","id":"anchor","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"anchor"}}"#,
        "\n",
        r#"{"type":"message","id":"z","parentId":"anchor","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"branch"}}"#,
        "\n",
        r#"{"type":"label","id":"a","parentId":"anchor","timestamp":"2026-01-01T09:00:02.000Z","label":"metadata child"}"#,
        "\n",
        r#"{"type":"message","id":"deep","parentId":"a","timestamp":"2026-01-01T09:00:03.000Z","message":{"role":"user","content":"not immediate"}}"#,
        "\n",
    ));
    let window = context(root.path(), "session", "anchor", 0, 1).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["anchor"]
    );
    assert_eq!(
        window.fork,
        Some(Fork {
            entry_id: "anchor".into(),
            children: vec!["a".into(), "z".into()]
        })
    );
}

#[test]
fn following_entries_follow_child_links_and_never_include_siblings_or_roots() {
    let root = session(concat!(
        r#"{"type":"message","id":"last","parentId":"next","timestamp":"0","message":{"role":"user","content":"last"}}"#,
        "\n",
        r#"{"type":"message","id":"a","parentId":"parent","timestamp":"2","message":{"role":"user","content":"anchor"}}"#,
        "\n",
        r#"{"type":"message","id":"sibling","parentId":"parent","timestamp":"3","message":{"role":"user","content":"sibling"}}"#,
        "\n",
        r#"{"type":"message","id":"root","timestamp":"3","message":{"role":"user","content":"root"}}"#,
        "\n",
        r#"{"type":"message","id":"next","parentId":"a","timestamp":"1","message":{"role":"assistant","content":"next"}}"#,
        "\n",
    ));
    for (after, ids) in [
        (1, vec!["a", "next"]),
        (2, vec!["a", "next", "last"]),
        (20, vec!["a", "next", "last"]),
    ] {
        assert_eq!(
            context(root.path(), "session", "a", 0, after)
                .unwrap()
                .entries
                .iter()
                .map(|e| e.id.as_str())
                .collect::<Vec<_>>(),
            ids
        );
    }
}

#[test]
fn window_counts_only_entries_that_have_a_selected_block() {
    let root = session(concat!(
        r#"{"type":"message","id":"older","timestamp":"t1","message":{"role":"user","content":"too far"}}"#,
        "\n",
        r#"{"type":"message","id":"before","parentId":"older","timestamp":"t2","message":{"role":"user","content":"before"}}"#,
        "\n",
        r#"{"type":"message","id":"call","parentId":"before","timestamp":"t3","message":{"role":"assistant","content":[{"type":"toolCall","name":"read"}]}}"#,
        "\n",
        r#"{"type":"message","id":"anchor","parentId":"call","timestamp":"t4","message":{"role":"assistant","content":"anchor"}}"#,
        "\n",
        r#"{"type":"message","id":"result","parentId":"anchor","timestamp":"t5","message":{"role":"toolResult","content":"skip this"}}"#,
        "\n",
        r#"{"type":"message","id":"after","parentId":"result","timestamp":"t6","message":{"role":"assistant","content":[{"type":"text","text":"first"},{"type":"thinking","thinking":"skip this"},{"type":"text","text":"second"}]}}"#,
        "\n",
        r#"{"type":"message","id":"later","parentId":"after","timestamp":"t7","message":{"role":"user","content":"too far"}}"#,
    ));
    let source = Source {
        harness: rutter::harness::Harness::Pi,
        location: Location::Root(root.path().to_path_buf()),
    };
    let window = rutter::session::context(
        &source,
        "session",
        "anchor",
        1,
        1,
        &[Kind::User, Kind::Assistant],
    )
    .unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        ["before", "anchor", "after"]
    );
    assert_eq!(
        window.entries[2]
            .blocks
            .iter()
            .map(|block| (block.kind, block.text.as_str()))
            .collect::<Vec<_>>(),
        [(Kind::Assistant, "first"), (Kind::Assistant, "second")]
    );
}

#[test]
fn ancestors_skip_metadata_and_empty_entries_without_spending_count() {
    let root = session(concat!(
        r#"{"type":"message","id":"old","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"old"}}"#,
        "\n",
        r#"{"type":"custom","id":"state","parentId":"old","timestamp":"2026-01-01T09:00:01.000Z","data":"secret"}"#,
        "\n",
        r#"{"type":"message","id":"system","parentId":"state","timestamp":"2026-01-01T09:00:02.000Z","message":{"role":"system","content":"secret"}}"#,
        "\n",
        r#"{"type":"message","id":"empty","parentId":"system","timestamp":"2026-01-01T09:00:03.000Z","message":{"role":"assistant","content":[{"type":"text","text":""},{"type":"image","data":"secret"}]}}"#,
        "\n",
        r#"{"type":"message","id":"a","parentId":"empty","timestamp":"2026-01-01T09:00:04.000Z","message":{"role":"user","content":"anchor"}}"#,
        "\n",
    ));
    let window = context(root.path(), "session", "a", 1, 0).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["old", "a"]
    );
}

#[test]
fn ancestors_follow_links_instead_of_file_or_timestamp_order() {
    let root = session(concat!(
        r#"{"type":"message","id":"a","parentId":"middle","timestamp":"1","message":{"role":"user","content":"anchor"}}"#,
        "\n",
        r#"{"type":"message","id":"oldest","parentId":null,"timestamp":"3","message":{"role":"user","content":"oldest"}}"#,
        "\n",
        r#"{"type":"message","id":"unrelated","timestamp":"2","message":{"role":"user","content":"not linked"}}"#,
        "\n",
        r#"{"type":"message","id":"middle","parentId":"oldest","timestamp":"4","message":{"role":"assistant","content":"middle"}}"#,
        "\n",
    ));
    let window = context(root.path(), "session", "a", 2, 0).unwrap();
    assert_eq!(
        window
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["oldest", "middle", "a"]
    );
    assert_eq!(
        context(root.path(), "session", "a", 1, 0)
            .unwrap()
            .entries
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["middle", "a"]
    );
}

#[test]
fn nonconversation_anchors_keep_identity_without_exposing_payloads() {
    for entry in [
        serde_json::json!({"type":"message","message":{"role":"system","content":"secret"}}),
        serde_json::json!({"type":"message","message":{"role":"bashExecution","content":"secret","command":"secret","output":"secret"}}),
        serde_json::json!({"type":"custom","data":{"secret":"secret"},"content":"secret"}),
        serde_json::json!({"type":"model_change","provider":"secret"}),
        serde_json::json!({"type":"message","message":{"role":"assistant","content":[{"type":"thinking","thinking":"","thinkingSignature":"secret"},{"type":"image","data":"secret"}]}}),
        serde_json::json!({"type":"message","message":{"role":"user","content":""}}),
    ] {
        let mut entry = entry;
        entry["id"] = "a".into();
        entry["timestamp"] = "2026-01-01T09:00:00.000Z".into();
        let root = session(&entry.to_string());
        assert_eq!(
            context(root.path(), "session", "a", 0, 0).unwrap().entries,
            [ContextEntry {
                id: "a".into(),
                timestamp: "2026-01-01T09:00:00.000Z".into(),
                boundary: None,
                blocks: vec![]
            }]
        );
    }
}

#[test]
fn all_conversation_roles_support_string_and_list_text() {
    for (role, kind) in [
        ("user", Kind::User),
        ("assistant", Kind::Assistant),
        ("toolResult", Kind::ToolResult),
        ("custom_message", Kind::CustomMessage),
    ] {
        for content in [
            serde_json::json!("visible"),
            serde_json::json!([{"type":"image","data":"secret"},{"type":"thinking","thinking":"not assistant"},{"type":"toolCall","name":"not assistant"},{"type":"text","text":"visible"}]),
        ] {
            let line = if role == "custom_message" {
                serde_json::json!({"type":role,"id":"a","timestamp":"2026-01-01T09:00:00.000Z","content":content,"details":{"secret":"hidden"}})
            } else {
                serde_json::json!({"type":"message","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":role,"content":content}})
            };
            let root = session(&line.to_string());
            let window = context(root.path(), "session", "a", 0, 0).unwrap();
            if role != "assistant" || content.is_string() {
                assert_eq!(
                    window.entries[0].blocks,
                    [ContextBlock {
                        kind,
                        text: "visible".into()
                    }],
                    "{role}: {content}"
                );
            } else {
                assert_eq!(
                    window.entries[0].blocks.last().unwrap(),
                    &ContextBlock {
                        kind,
                        text: "visible".into()
                    }
                );
            }
        }
    }
}

#[test]
fn assistant_blocks_keep_original_order_without_empty_or_opaque_payloads() {
    let root = session(
        r#"{"type":"message","id":"a","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"assistant","content":[{"type":"text","text":"first"},{"type":"image","data":"secret image"},{"type":"thinking","thinking":"reason","thinkingSignature":"secret signature"},{"type":"thinking","thinking":"","thinkingSignature":"encrypted"},{"type":"toolCall","name":"read","arguments":{"path":"x"}},{"type":"text","text":"last"},{"type":"text","text":""}]}}"#,
    );
    let window = context(root.path(), "session", "a", 0, 0).unwrap();
    assert_eq!(window.entries.len(), 1);
    assert_eq!(window.entries[0].timestamp, "2026-01-01T09:00:00.000Z");
    let blocks: Vec<_> = window.entries[0]
        .blocks
        .iter()
        .map(|b| (b.kind, b.text.as_str()))
        .collect();
    assert_eq!(
        blocks,
        [
            (Kind::Assistant, "first"),
            (Kind::Thinking, "reason"),
            (Kind::ToolCall, r#"read {"path":"x"}"#),
            (Kind::Assistant, "last")
        ]
    );
}

#[test]
fn an_anchor_with_no_timestamp_is_not_an_entry() {
    let root = session(
        r#"{"type":"message","id":"anchor","message":{"role":"user","content":"no time"}}"#,
    );
    let error = context(root.path(), "session", "anchor", 0, 0).unwrap_err();
    assert_entry_not_found(error, "session", "anchor");
}

#[test]
fn zero_window_returns_the_complete_string_anchor() {
    let text = format!("  École\n\n{}\n", "long text ".repeat(80));
    let root = session(&serde_json::json!({"type":"message","id":"anchor","timestamp":"time","message":{"role":"user","content":text}}).to_string());
    assert_eq!(
        context(root.path(), "session", "anchor", 0, 0).unwrap(),
        ContextWindow {
            session_id: "session".into(),
            anchor_id: "anchor".into(),
            kinds: Kind::ALL.to_vec(),
            entries: vec![ContextEntry {
                id: "anchor".into(),
                timestamp: "time".into(),
                boundary: None,
                blocks: vec![ContextBlock {
                    kind: Kind::User,
                    text
                }],
            }],
            fork: None,
        }
    );
}

#[test]
fn session_directory_finds_files_directly_inside_and_names_the_directory_when_absent() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("time_session.jsonl"),
        r#"{"type":"label","id":"a","timestamp":"2026-01-01T09:00:00.000Z"}"#,
    )
    .unwrap();
    let source = Source {
        harness: rutter::harness::Harness::Pi,
        location: Location::SessionDir(dir.path().to_path_buf()),
    };
    assert_eq!(
        rutter::session::context(&source, "session", "a", 0, 0, &Kind::ALL)
            .unwrap()
            .entries[0]
            .id,
        "a"
    );
    let error = rutter::session::context(&source, "other", "a", 0, 0, &Kind::ALL).unwrap_err();
    assert_session_not_found(error, "other", dir.path());
}

#[test]
fn missing_session_names_the_root_even_when_the_root_exists() {
    let root = session(r#"{"type":"label","id":"a","timestamp":"2026-01-01T09:00:00.000Z"}"#);
    let error = context(root.path(), "other", "a", 0, 0).unwrap_err();
    assert_session_not_found(error, "other", root.path());
}
