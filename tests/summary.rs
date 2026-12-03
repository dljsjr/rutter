use std::path::Path;

use rutter::scope::{SessionFile, Source, discover};
use rutter::summary::{SessionSummary, summaries};
use rutter::time::{self, TimeRange};

mod common;

use common::read_failure;

#[test]
fn missing_pi_file_alone_gives_no_summaries() {
    let dir = tempfile::tempdir().unwrap();
    let missing = SessionFile {
        path: dir.path().join("missing.jsonl"),
        session_id: "missing".into(),
        project_dir: None,
        parent: None,
    };
    assert!(
        summaries(
            rutter::harness::Harness::Pi,
            &[missing],
            &TimeRange::default()
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn missing_claude_code_file_alone_gives_no_summaries() {
    let dir = tempfile::tempdir().unwrap();
    let missing = SessionFile {
        path: dir.path().join("missing.jsonl"),
        session_id: "missing".into(),
        project_dir: None,
        parent: None,
    };
    assert!(
        summaries(
            rutter::harness::Harness::ClaudeCode,
            &[missing],
            &TimeRange::default()
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn missing_files_among_real_sessions_keep_the_real_summaries_for_both_harnesses() {
    use rutter::harness::Harness;

    for (harness, fixture) in [
        (
            Harness::Pi,
            "fixtures/sessions/--Users-me-proj-a--/2026-01-01T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000001.jsonl",
        ),
        (
            Harness::ClaudeCode,
            "fixtures/claude-code/projects/-Users-me-proj-a/11111111-0000-4000-8000-000000000001.jsonl",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let real = SessionFile {
            path: dir.path().join("real.jsonl"),
            session_id: "real".into(),
            project_dir: None,
            parent: None,
        };
        std::fs::copy(fixture, &real.path).unwrap();
        let expected =
            summaries(harness, std::slice::from_ref(&real), &TimeRange::default()).unwrap();
        let missing = SessionFile {
            path: dir.path().join("vanished.jsonl"),
            session_id: "missing".into(),
            project_dir: None,
            parent: None,
        };
        let actual = summaries(harness, &[missing, real], &TimeRange::default()).unwrap();
        assert!(!expected.is_empty());
        assert_eq!(actual, expected, "{harness:?}");
    }
}

#[test]
fn non_session_files_with_typed_entries_are_not_summarized() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        "fixtures/sessions/--Users-me-proj-a--/2026-01-01T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000001.jsonl",
        dir.path().join("session.jsonl"),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("notes.jsonl"),
        r#"{"type":"probe","id":"p1","timestamp":"2026-01-01T00:00:00.000Z"}"#,
    )
    .unwrap();
    let files = discover(&Source {
        harness: rutter::harness::Harness::Pi,
        location: rutter::scope::Location::SessionDir(dir.path().into()),
    })
    .unwrap();
    let rows = summaries(rutter::harness::Harness::Pi, &files, &TimeRange::default()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].session_id, "session");
}

#[test]
fn fixture_values_match_the_documented_rows() {
    let files = discover(&Source {
        harness: rutter::harness::Harness::Pi,
        location: rutter::scope::Location::Root(Path::new("fixtures/sessions").into()),
    })
    .unwrap()
    .into_iter()
    .filter(|file| file.parent.is_none())
    .collect::<Vec<_>>();
    let rows = summaries(rutter::harness::Harness::Pi, &files, &TimeRange::default()).unwrap();
    let expected = [
        (
            "aaaaaaaa-0000-4000-8000-000000000001",
            "2026-01-01T09:00:00.000Z",
            "/Users/me/proj/a",
            "2026-01-02T09:01:05.000Z",
            "a15",
            5,
            3,
            "Amber garden plans grow.",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "2026-01-02T09:00:00.000Z",
            "/Users/me/proj/b",
            "2026-01-02T09:00:13.000Z",
            "b13",
            3,
            5,
            "Shared ORCHARD meadow.",
        ),
    ]
    .into_iter()
    .map(
        |(id, started, cwd, activity, entry, user, assistant, text)| SessionSummary {
            session_id: id.into(),
            started: started.into(),
            cwd: cwd.into(),
            name: None,
            last_activity: activity.into(),
            last_entry_id: entry.into(),
            user_messages: user,
            assistant_messages: assistant,
            first_user_text: Some(text.into()),
        },
    )
    .collect::<Vec<_>>();
    assert_eq!(rows, expected);
}

fn session(dir: &Path, id: &str, entries: &[serde_json::Value]) -> SessionFile {
    let path = dir.join(format!("{id}.jsonl"));
    let mut lines = vec![
        serde_json::json!({"type":"session", "version":3, "id":"header-id",
        "timestamp":"2026-01-01T09:00:00.000Z", "cwd":"/work/x"})
        .to_string(),
    ];
    lines.extend(entries.iter().map(ToString::to_string));
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    SessionFile {
        path,
        session_id: id.into(),
        project_dir: None,
        parent: None,
    }
}

fn message(id: &str, second: u8, role: &str, content: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"type":"message", "id":id,
        "timestamp":format!("2026-01-01T09:00:{second:02}.000Z"),
        "message":{"role":role,"content":content}})
}

#[test]
fn equal_activity_is_ordered_by_the_supplied_session_id() {
    let dir = tempfile::tempdir().unwrap();
    let entries = [message("u", 1, "user", "text".into())];
    let mut files = [
        session(dir.path(), "z", &entries),
        session(dir.path(), "a", &entries),
    ];
    files[0].session_id = "a".into();
    files[1].session_id = "z".into();
    let rows = summaries(rutter::harness::Harness::Pi, &files, &TimeRange::default()).unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| r.session_id.as_str())
            .collect::<Vec<_>>(),
        ["a", "z"]
    );
}

#[test]
fn since_includes_the_bound_and_excludes_sessions_without_entries_in_range() {
    let dir = tempfile::tempdir().unwrap();
    let files = [
        session(
            dir.path(),
            "selected",
            &[
                message("early", 1, "user", "early".into()),
                message("on", 2, "user", "on".into()),
                message("late", 3, "assistant", "late".into()),
            ],
        ),
        session(
            dir.path(),
            "excluded",
            &[message("old", 1, "user", "old".into())],
        ),
    ];
    let range = TimeRange {
        since: Some(time::since("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
        until: None,
    };
    let rows = summaries(rutter::harness::Harness::Pi, &files, &range).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].user_messages, 1);
    assert_eq!(rows[0].assistant_messages, 1);
    assert_eq!(rows[0].first_user_text.as_deref(), Some("on"));
    assert_eq!(rows[0].last_entry_id, "late");
    assert_eq!(rows[0].started, "2026-01-01T09:00:00.000Z");
    assert_eq!(rows[0].cwd, "/work/x");
}

#[test]
fn until_excludes_the_bound_and_makes_an_earlier_parent_the_last_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut late = message("late", 2, "assistant", "late".into());
    late["parentId"] = "early".into();
    let file = session(
        dir.path(),
        "s",
        &[message("early", 1, "user", "early".into()), late],
    );
    let range = TimeRange {
        since: None,
        until: Some(time::until("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
    };
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &range).unwrap();
    assert_eq!(rows[0].last_entry_id, "early");
    assert_eq!(rows[0].last_activity, "2026-01-01T09:00:01.000Z");
    assert_eq!(rows[0].assistant_messages, 0);
}

#[test]
fn latest_name_ignores_the_range() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            serde_json::json!({"type":"session_info","id":"n1","timestamp":"2026-01-01T09:00:00.001Z","name":"old"}),
            message("u", 1, "user", "text".into()),
            serde_json::json!({"type":"session_info","id":"n2","timestamp":"2026-01-01T09:00:03.000Z","name":"latest"}),
        ],
    );
    let range = TimeRange {
        since: Some(time::since("2026-01-01T09:00:01Z", &jiff::tz::TimeZone::UTC).unwrap()),
        until: Some(time::until("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
    };
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &range).unwrap();
    assert_eq!(rows[0].name.as_deref(), Some("latest"));
    assert_eq!(rows[0].last_entry_id, "u");
}

#[test]
fn empty_latest_name_removes_an_older_name() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            serde_json::json!({"type":"session_info","id":"n1","timestamp":"2026-01-01T09:00:01.000Z","name":"old"}),
            serde_json::json!({"type":"session_info","id":"n2","timestamp":"2026-01-01T09:00:02.000Z","name":""}),
        ],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0].name,
        None
    );
}

#[test]
fn first_user_text_is_cut_to_one_thousand_characters_not_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[message("u", 1, "user", "é🌱".repeat(600).into())],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .first_user_text,
        Some("é🌱".repeat(500))
    );
}

#[test]
fn first_user_text_can_end_inside_a_grapheme() {
    let dir = tempfile::tempdir().unwrap();
    let prefix = format!("{}e", "🌱".repeat(999));
    let text = format!("{prefix}\u{301} and more");
    let file = session(dir.path(), "s", &[message("u", 1, "user", text.into())]);
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(rows[0].first_user_text.as_deref(), Some(prefix.as_str()));
}

#[test]
fn latest_timestamp_selects_the_leaf_not_its_parent() {
    let dir = tempfile::tempdir().unwrap();
    let parent = message("parent", 2, "user", "parent".into());
    let mut leaf = message("leaf", 2, "assistant", "leaf".into());
    leaf["parentId"] = "parent".into();
    let file = session(dir.path(), "s", &[parent, leaf]);
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .last_entry_id,
        "leaf"
    );
}

#[test]
fn last_activity_includes_parent_timestamps_even_when_the_leaf_is_older() {
    let dir = tempfile::tempdir().unwrap();
    let parent = message("parent", 3, "user", "parent".into());
    let mut leaf = message("leaf", 2, "assistant", "leaf".into());
    leaf["parentId"] = "parent".into();
    let file = session(dir.path(), "s", &[parent, leaf]);
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(rows[0].last_entry_id, "leaf");
    assert_eq!(rows[0].last_activity, "2026-01-01T09:00:03.000Z");
}

#[test]
fn latest_timestamp_selects_the_leaf_whatever_the_order_of_the_ids() {
    let dir = tempfile::tempdir().unwrap();
    let first = message("a", 2, "user", "first".into());
    let mut second = message("c", 2, "assistant", "second".into());
    second["parentId"] = "a".into();
    let mut leaf = message("b", 2, "user", "leaf".into());
    leaf["parentId"] = "c".into();
    let file = session(dir.path(), "s", &[first, second, leaf]);
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .last_entry_id,
        "b"
    );
}

#[test]
fn header_only_session_is_not_returned() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(dir.path(), "s", &[]);
    assert!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn no_user_message_has_no_first_text() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[message("a", 1, "assistant", "reply".into())],
    );
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(rows[0].first_user_text, None);
    assert_eq!(rows[0].user_messages, 0);
}

#[test]
fn image_only_first_user_does_not_take_text_from_a_later_message() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            message("later", 2, "user", "later text".into()),
            message(
                "first",
                1,
                "user",
                serde_json::json!([{"type":"image","data":"abc"}]),
            ),
        ],
    );
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(rows[0].first_user_text, None);
    assert_eq!(rows[0].user_messages, 2);
}

#[test]
fn list_content_uses_only_the_first_text_element_in_list_order() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[message(
            "u",
            1,
            "user",
            serde_json::json!([
                {"type":"image","text":"not text"}, {"type":"text","text":"first"}, {"type":"text","text":"second"}
            ]),
        )],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .first_user_text
            .as_deref(),
        Some("first")
    );
}

#[test]
fn first_user_text_skips_empty_blocks_in_the_first_user_entry() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[message(
            "u",
            1,
            "user",
            serde_json::json!([
                {"type":"text", "text":""}, {"type":"text", "text":"first block"}
            ]),
        )],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .first_user_text
            .as_deref(),
        Some("first block")
    );
}

#[test]
fn empty_first_user_entry_has_no_first_text() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            message("u", 1, "user", "".into()),
            message("later", 2, "user", "later".into()),
        ],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .first_user_text,
        None
    );
}

#[test]
fn tied_leaves_choose_the_greatest_id() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            message("a", 1, "assistant", "a".into()),
            message("z", 1, "assistant", "z".into()),
        ],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .last_entry_id,
        "z"
    );
}

#[test]
fn tied_first_users_choose_the_smallest_id() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            message("z", 1, "user", "z".into()),
            message("a", 1, "user", "a".into()),
        ],
    );
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .first_user_text
            .as_deref(),
        Some("a")
    );
}

#[test]
fn fork_chooses_the_newest_leaf_even_when_an_older_leaf_is_stored_last() {
    let dir = tempfile::tempdir().unwrap();
    let parent = message("parent", 1, "user", "start".into());
    let mut newest = message("new", 3, "assistant", "new".into());
    newest["parentId"] = "parent".into();
    let mut older = message("old", 2, "assistant", "old".into());
    older["parentId"] = "parent".into();
    let file = session(dir.path(), "s", &[parent, newest, older]);
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(rows[0].last_entry_id, "new");
    assert_eq!(rows[0].assistant_messages, 2);
}

#[test]
fn stored_state_can_be_the_last_entry() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(
        dir.path(),
        "s",
        &[
            message("u", 1, "user", "text".into()),
            serde_json::json!({"type":"custom","id":"state","parentId":"u","timestamp":"2026-01-01T09:00:02.000Z","data":{}}),
        ],
    );
    let rows = summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(rows[0].last_entry_id, "state");
    assert_eq!(rows[0].last_activity, "2026-01-01T09:00:02.000Z");
    assert_eq!(rows[0].user_messages, 1);
    assert_eq!(rows[0].assistant_messages, 0);
}

#[test]
fn incomplete_last_line_does_not_change_the_summary() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let file = session(dir.path(), "s", &[message("u", 1, "user", "text".into())]);
    let before = summaries(
        rutter::harness::Harness::Pi,
        std::slice::from_ref(&file),
        &TimeRange::default(),
    )
    .unwrap();
    let mut output = std::fs::OpenOptions::new()
        .append(true)
        .open(&file.path)
        .unwrap();
    write!(output, "{{\"type\":\"message\",\"id\":\"cut").unwrap();
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap(),
        before
    );
}

#[test]
fn quoted_path_is_read_literally() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("it's ') a directory");
    std::fs::create_dir(&path).unwrap();
    let file = session(&path, "s", &[message("u", 1, "user", "text".into())]);
    assert_eq!(
        summaries(rutter::harness::Harness::Pi, &[file], &TimeRange::default()).unwrap()[0]
            .session_id,
        "s"
    );
}

#[test]
fn read_error_names_the_session_path() {
    let dir = tempfile::tempdir().unwrap();
    let file = session(dir.path(), "s", &[]);
    std::fs::remove_file(&file.path).unwrap();
    std::fs::create_dir(&file.path).unwrap();
    let error = summaries(
        rutter::harness::Harness::Pi,
        std::slice::from_ref(&file),
        &TimeRange::default(),
    )
    .unwrap_err();
    assert_eq!(read_failure(&error).0, file.path);
}

#[test]
fn multiple_read_errors_report_the_first_file_in_input_order() {
    let dir = tempfile::tempdir().unwrap();
    let make_unreadable = |id| {
        let file = session(dir.path(), id, &[]);
        std::fs::remove_file(&file.path).unwrap();
        std::fs::create_dir(&file.path).unwrap();
        file
    };
    let mut files = [make_unreadable("z"), make_unreadable("a")];
    for _ in 0..2 {
        let error =
            summaries(rutter::harness::Harness::Pi, &files, &TimeRange::default()).unwrap_err();
        assert_eq!(read_failure(&error).0, files[0].path);
        files.reverse();
    }
}

#[test]
fn empty_file_list_returns_no_rows() {
    assert!(
        summaries(rutter::harness::Harness::Pi, &[], &TimeRange::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn entries_whose_parents_form_a_cycle_have_no_leaf_and_name_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = message("a", 1, "user", "text".into());
    first["parentId"] = "b".into();
    let mut second = message("b", 2, "assistant", "reply".into());
    second["parentId"] = "a".into();
    let file = session(dir.path(), "looped", &[first, second]);
    let error = summaries(
        rutter::harness::Harness::Pi,
        std::slice::from_ref(&file),
        &TimeRange::default(),
    )
    .unwrap_err();
    assert!(
        matches!(&error, rutter::error::Error::NoLeafEntry { session_id } if session_id == "looped"),
        "{error:?}"
    );
}
