use rutter::block::Kind;
use rutter::context::{Boundary, ContextWindow, Fork};
use rutter::error::Error;
use rutter::harness::Harness;
use rutter::scope::{Location, Source};
use rutter::session::{ContextAnchor, context, context_batch};

const FIRST: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const SECOND: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const CODEX_ROOT: &str = "01a1aa6c-5a40-7000-8000-000000000001";
const CODEX_WORKER: &str = "01a1aa6c-6a18-7000-8000-000000000002";

fn pi_source() -> Source {
    Source {
        harness: Harness::Pi,
        location: Location::Root("fixtures/sessions".into()),
    }
}

fn codex_source() -> Source {
    Source {
        harness: Harness::Codex,
        location: Location::Root("fixtures/codex".into()),
    }
}

fn at<'a>(session_id: &'a str, entry_id: &'a str) -> ContextAnchor<'a> {
    ContextAnchor {
        session_id,
        entry_id,
    }
}

fn assert_single_parity(
    source: &Source,
    anchors: &[ContextAnchor<'_>],
    before: usize,
    after: usize,
    kinds: &[Kind],
) -> Vec<ContextWindow> {
    let expected: Vec<_> = anchors
        .iter()
        .map(|anchor| {
            context(
                source,
                anchor.session_id,
                anchor.entry_id,
                before,
                after,
                kinds,
            )
            .unwrap()
        })
        .collect();
    let batch = context_batch(source, anchors, before, after, kinds).unwrap();
    assert_eq!(batch, expected);
    batch
}

#[test]
fn overlapping_and_repeated_anchors_keep_the_same_blocks_as_single_context() {
    let anchors = [at(FIRST, "a4"), at(FIRST, "a5"), at(FIRST, "a4")];
    assert_single_parity(&pi_source(), &anchors, 1, 1, &Kind::SHOWN);
}

#[test]
fn windows_from_interleaved_sessions_keep_request_order() {
    let anchors = [at(FIRST, "a13"), at(SECOND, "b5"), at(FIRST, "a15")];
    assert_single_parity(&pi_source(), &anchors, 1, 0, &Kind::SHOWN);
}

#[test]
fn a_batch_resolves_nested_and_top_level_anchors_together() {
    let nested_id = format!("{CODEX_ROOT}/{CODEX_WORKER}");
    let anchors = [at(CODEX_ROOT, "11"), at(&nested_id, "11")];
    let windows = assert_single_parity(&codex_source(), &anchors, 1, 1, &Kind::SHOWN);
    assert_ne!(windows[0].entries, windows[1].entries);
}

#[test]
fn overlapping_windows_keep_compaction_and_branch_marks_without_spending_context() {
    let anchors = [at(FIRST, "a13"), at(FIRST, "a12")];
    let windows = assert_single_parity(&pi_source(), &anchors, 1, 1, &Kind::SHOWN);
    let entries: Vec<_> = windows[0]
        .entries
        .iter()
        .map(|entry| (entry.id.as_str(), entry.boundary.clone()))
        .collect();
    assert_eq!(
        entries,
        [
            ("a9", None),
            (
                "a11",
                Some(Boundary::Compaction {
                    first_kept: Some("a1".into())
                })
            ),
            ("a12", Some(Boundary::BranchSummary)),
            ("a13", None),
            ("a14", None),
        ]
    );
}

#[test]
fn a_window_stops_at_its_immediate_fork_even_when_another_window_opens_one_branch() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("session.jsonl"),
        [
            r#"{"type":"message","id":"fork","timestamp":"t1","message":{"role":"user","content":"question"}}"#,
            r#"{"type":"message","id":"right","parentId":"fork","timestamp":"t2","message":{"role":"assistant","content":"first answer"}}"#,
            r#"{"type":"label","id":"left","parentId":"fork","timestamp":"t3","label":"the other branch"}"#,
            r#"{"type":"message","id":"leaf","parentId":"left","timestamp":"t4","message":{"role":"assistant","content":"second answer"}}"#,
        ]
        .join("\n"),
    )
    .unwrap();
    let source = Source {
        harness: Harness::Pi,
        location: Location::SessionDir(dir.path().to_path_buf()),
    };
    let anchors = [at("session", "fork"), at("session", "leaf")];
    let windows = assert_single_parity(&source, &anchors, 1, 1, &Kind::SHOWN);
    assert_eq!(windows[0].entries.len(), 1);
    assert_eq!(
        windows[0].fork,
        Some(Fork {
            entry_id: "fork".into(),
            children: vec!["left".into(), "right".into()],
        })
    );
    assert_eq!(windows[1].fork, None);
}

#[test]
fn shared_kinds_filter_blocks_before_counting_each_window() {
    let kinds = [Kind::Assistant, Kind::User];
    let anchors = [at(FIRST, "a5"), at(FIRST, "a6")];
    let windows = assert_single_parity(&pi_source(), &anchors, 1, 1, &kinds);
    let entries: Vec<_> = windows[1]
        .entries
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(entries, ["a5", "a6", "a11", "a12", "a13"]);
    assert!(windows[1].entries[1].blocks.is_empty());
    assert_eq!(windows[1].entries[0].blocks.len(), 1);
    assert_eq!(windows[1].entries[0].blocks[0].kind, Kind::Assistant);
}

#[test]
fn a_missing_entry_returns_its_coordinates_instead_of_partial_windows() {
    let anchors = [at(FIRST, "a4"), at(FIRST, "no-entry")];
    let error = context_batch(&pi_source(), &anchors, 0, 0, &Kind::SHOWN).unwrap_err();
    assert!(
        matches!(&error, Error::EntryNotFound { session_id, entry_id }
            if session_id == FIRST && entry_id == "no-entry"),
        "{error:?}"
    );
}

#[test]
fn discovering_a_nested_anchor_does_not_resolve_its_bare_id_as_top_level() {
    let source = codex_source();
    let nested_id = format!("{CODEX_ROOT}/{CODEX_WORKER}");
    let anchors = [at(&nested_id, "11"), at(CODEX_WORKER, "11")];
    let error = context_batch(&source, &anchors, 0, 0, &Kind::SHOWN).unwrap_err();
    assert!(
        matches!(&error, Error::SessionNotFoundUnder { session_id, path }
            if session_id == CODEX_WORKER && path == source.path()),
        "{error:?}"
    );
}

#[test]
fn an_ambiguous_session_returns_all_matching_paths_instead_of_partial_windows() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first_shared.jsonl");
    let second = dir.path().join("second_shared.jsonl");
    for path in [&second, &first, &dir.path().join("unique.jsonl")] {
        std::fs::write(
            path,
            r#"{"type":"message","id":"a","timestamp":"t1","message":{"role":"user","content":"question"}}"#,
        )
        .unwrap();
    }
    let source = Source {
        harness: Harness::Pi,
        location: Location::SessionDir(dir.path().to_path_buf()),
    };
    let anchors = [at("unique", "a"), at("shared", "a")];
    let error = context_batch(&source, &anchors, 0, 0, &Kind::SHOWN).unwrap_err();
    assert!(
        matches!(&error, Error::AmbiguousSession { session_id, paths }
            if session_id == "shared" && *paths == [first, second]),
        "{error:?}"
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_requested_file_returns_its_read_error_instead_of_partial_windows() {
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let unreadable = dir.path().join("unreadable.jsonl");
    for path in [&unreadable, &dir.path().join("readable.jsonl")] {
        std::fs::write(
            path,
            r#"{"type":"message","id":"a","timestamp":"t1","message":{"role":"user","content":"question"}}"#,
        )
        .unwrap();
    }
    std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o0)).unwrap();
    if std::fs::File::open(&unreadable).is_ok() {
        return;
    }
    let source = Source {
        harness: Harness::Pi,
        location: Location::SessionDir(dir.path().to_path_buf()),
    };
    let anchors = [at("readable", "a"), at("unreadable", "a")];
    let error = context_batch(&source, &anchors, 0, 0, &Kind::SHOWN).unwrap_err();
    assert!(
        matches!(&error, Error::Read { path, source }
            if path == &unreadable && source.kind() == ErrorKind::PermissionDenied),
        "{error:?}"
    );
}
