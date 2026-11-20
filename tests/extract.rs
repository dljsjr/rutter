use rutter::block::Kind;
use rutter::harness::{Harness, Row, Tool};
use rutter::scope::{Location, SessionFile, Source, discover};
use rutter::time::{self, TimeRange};
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
struct FixtureBlock {
    session_id: String,
    entry_id: String,
    timestamp: String,
    kind: Kind,
    text: String,
}

fn read_blocks(
    harness: Harness,
    files: &[SessionFile],
    range: &TimeRange,
) -> anyhow::Result<Vec<FixtureBlock>> {
    let mut blocks = Vec::new();
    for file in files {
        harness.read(&file.path, |row| {
            if let Row::Block(block) = row
                && range.contains(block.timestamp)
            {
                blocks.push(FixtureBlock {
                    session_id: file.session_id.clone(),
                    entry_id: block.entry_id.to_owned(),
                    timestamp: block.timestamp.to_owned(),
                    kind: block.kind,
                    text: block.text.to_owned(),
                });
            }
        })?;
    }
    Ok(blocks)
}

fn source(root: &Path) -> Source {
    Source {
        harness: Harness::Pi,
        location: Location::Root(root.to_path_buf()),
    }
}

fn text_blocks(root: &Path) -> anyhow::Result<Vec<FixtureBlock>> {
    read_blocks(
        Harness::Pi,
        &discover(&source(root))?
            .into_iter()
            .filter(|file| file.parent.is_none())
            .collect::<Vec<_>>(),
        &TimeRange::default(),
    )
}

fn sorted(mut blocks: Vec<FixtureBlock>) -> Vec<FixtureBlock> {
    blocks.sort_by(|a, b| {
        (&a.session_id, &a.entry_id, &a.text).cmp(&(&b.session_id, &b.entry_id, &b.text))
    });
    blocks
}

#[test]
fn missing_pi_file_alone_gives_no_blocks() {
    let dir = tempfile::tempdir().unwrap();
    let file = SessionFile {
        path: dir.path().join("missing.jsonl"),
        session_id: "missing".into(),
        project_dir: None,
        parent: None,
    };
    assert!(
        read_blocks(Harness::Pi, &[file], &TimeRange::default(),)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn missing_claude_code_file_alone_gives_no_blocks() {
    let dir = tempfile::tempdir().unwrap();
    let missing = SessionFile {
        path: dir.path().join("missing.jsonl"),
        session_id: "missing".into(),
        project_dir: None,
        parent: None,
    };
    assert!(
        read_blocks(Harness::ClaudeCode, &[missing], &TimeRange::default(),)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn missing_files_among_real_sessions_keep_the_real_blocks_for_both_harnesses() {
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
            read_blocks(harness, std::slice::from_ref(&real), &TimeRange::default()).unwrap();
        let missing = SessionFile {
            path: dir.path().join("vanished 'é\nfile.jsonl"),
            session_id: "missing".into(),
            project_dir: None,
            parent: None,
        };
        let actual = read_blocks(harness, &[missing, real], &TimeRange::default()).unwrap();
        assert!(!expected.is_empty());
        assert_eq!(sorted(actual), sorted(expected), "{harness:?}");
    }
}

#[test]
fn tool_results_extract_string_list_and_text_beside_image() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    let actual = sorted(
        blocks
            .into_iter()
            .filter(|b| b.kind == Kind::ToolResult)
            .collect(),
    );
    let expected = [
        (
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a6",
            "2026-01-01T09:00:06.000Z",
            "markertoolresult",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b7",
            "2026-01-02T09:00:07.000Z",
            "harbor beacon result.",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b8",
            "2026-01-02T09:00:08.000Z",
            "String beacon result.",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b9",
            "2026-01-02T09:00:09.000Z",
            "Image result text.",
        ),
    ]
    .into_iter()
    .map(|(session, entry, timestamp, text)| FixtureBlock {
        session_id: session.into(),
        entry_id: entry.into(),
        timestamp: timestamp.into(),
        kind: Kind::ToolResult,
        text: text.into(),
    })
    .collect();
    assert_eq!(actual, sorted(expected));
}

#[test]
fn custom_messages_extract_string_and_list_text() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    let actual = sorted(
        blocks
            .into_iter()
            .filter(|b| b.kind == Kind::CustomMessage)
            .collect(),
    );
    let expected = [
        (
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a9",
            "2026-01-01T09:00:09.000Z",
            "markercustommessage",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b10",
            "2026-01-02T09:00:10.000Z",
            "harbor custom note.",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b11",
            "2026-01-02T09:00:11.000Z",
            "List custom note.",
        ),
    ]
    .into_iter()
    .map(|(session, entry, timestamp, text)| FixtureBlock {
        session_id: session.into(),
        entry_id: entry.into(),
        timestamp: timestamp.into(),
        kind: Kind::CustomMessage,
        text: text.into(),
    })
    .collect();
    assert_eq!(actual, sorted(expected));
}

#[test]
fn thinking_extracts_readable_text_and_drops_encrypted() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    let actual = sorted(
        blocks
            .into_iter()
            .filter(|b| b.kind == Kind::Thinking)
            .collect(),
    );
    let expected = [
        (
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a5",
            "2026-01-01T09:00:05.000Z",
            "markerthinking",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b12",
            "2026-01-02T09:00:12.000Z",
            "Consider harbor routes.",
        ),
    ]
    .into_iter()
    .map(|(session, entry, timestamp, text)| FixtureBlock {
        session_id: session.into(),
        entry_id: entry.into(),
        timestamp: timestamp.into(),
        kind: Kind::Thinking,
        text: text.into(),
    })
    .collect();
    assert_eq!(actual, sorted(expected));
}

#[test]
fn tool_calls_include_name_and_arguments_or_name_alone() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    let actual = sorted(
        blocks
            .into_iter()
            .filter(|b| b.kind == Kind::ToolCall)
            .collect(),
    );
    let expected = [
        (
            "aaaaaaaa-0000-4000-8000-000000000001",
            "a5",
            "2026-01-01T09:00:05.000Z",
            r#"read {"path":"markertoolcall"}"#,
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b4",
            "2026-01-02T09:00:04.000Z",
            r#"read {"path":"notes.txt"}"#,
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b13",
            "2026-01-02T09:00:13.000Z",
            r#"read {"path":"harbor beacon"}"#,
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b13",
            "2026-01-02T09:00:13.000Z",
            "empty {}",
        ),
        (
            "bbbbbbbb-0000-4000-8000-000000000002",
            "b13",
            "2026-01-02T09:00:13.000Z",
            "missing",
        ),
    ]
    .into_iter()
    .map(|(session, entry, timestamp, text)| FixtureBlock {
        session_id: session.into(),
        entry_id: entry.into(),
        timestamp: timestamp.into(),
        kind: Kind::ToolCall,
        text: text.into(),
    })
    .collect();
    assert_eq!(actual, sorted(expected));
}

#[test]
fn harbor_and_beacon_have_the_documented_kind_counts() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    for kind in [
        Kind::Thinking,
        Kind::ToolCall,
        Kind::ToolResult,
        Kind::CustomMessage,
    ] {
        assert_eq!(
            blocks
                .iter()
                .filter(|b| b.kind == kind && b.text.contains("harbor"))
                .count(),
            1
        );
    }
    for kind in Kind::ALL {
        let expected = match kind {
            Kind::ToolCall => 1,
            Kind::ToolResult => 2,
            _ => 0,
        };
        assert_eq!(
            blocks
                .iter()
                .filter(|b| b.kind == kind && b.text.contains("beacon"))
                .count(),
            expected
        );
    }
}

fn readme_blocks(readme: &str) -> Vec<FixtureBlock> {
    readme
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let columns: Vec<_> = line.split('|').map(str::trim).collect();
            FixtureBlock {
                session_id: columns[1].trim_matches('`').into(),
                entry_id: columns[2].trim_matches('`').into(),
                timestamp: columns[3].trim_matches('`').into(),
                kind: columns[4].trim_matches('`').parse().unwrap(),
                text: columns[6].into(),
            }
        })
        .collect()
}

fn existing_fixture_tools(
    harness: Harness,
    root: &str,
) -> Vec<(String, u32, String, Option<String>)> {
    let files = discover(&Source {
        harness,
        location: Location::Root(root.into()),
    })
    .unwrap();
    let mut actual = Vec::new();
    for file in files {
        harness
            .read(&file.path, |row| {
                if let Row::Block(block) = row {
                    match (block.kind, block.tool) {
                        (Kind::ToolCall, Some(Tool::Call { id, name })) => actual.push((
                            block.entry_id.to_owned(),
                            block.ordinal,
                            id.to_owned(),
                            Some(name.to_owned()),
                        )),
                        (
                            Kind::ToolResult,
                            Some(Tool::Result {
                                call_id,
                                error: false,
                            }),
                        ) => {
                            actual.push((
                                block.entry_id.to_owned(),
                                block.ordinal,
                                call_id.to_owned(),
                                None,
                            ));
                        }
                        (Kind::ToolCall | Kind::ToolResult, _) | (_, Some(_)) => {
                            panic!("unexpected tool mark: {block:?}")
                        }
                        (_, None) => {}
                    }
                }
            })
            .unwrap();
    }
    actual.sort_unstable();
    actual
}

#[test]
fn pi_marks_the_existing_fixture_calls_and_successful_results() {
    let expected = [
        ("a5", 3, "call_1", Some("read")),
        ("a6", 1, "call_1", None),
        ("b13", 1, "call_d", Some("read")),
        ("b13", 2, "call_e", Some("empty")),
        ("b13", 3, "call_f", Some("missing")),
        ("b4", 1, "call_empty", Some("read")),
        ("b7", 1, "call_a", None),
        ("b8", 1, "call_b", None),
        ("b9", 1, "call_c", None),
    ]
    .map(|(entry, ordinal, id, name)| {
        (
            entry.to_owned(),
            ordinal,
            id.to_owned(),
            name.map(str::to_owned),
        )
    });
    assert_eq!(
        existing_fixture_tools(Harness::Pi, "fixtures/sessions"),
        expected
    );
}

#[test]
fn claude_code_marks_the_existing_fixture_calls_and_successful_results() {
    let expected = [
        ("a03", 2, "t1", Some("Read")),
        ("a03", 3, "t2", Some("Grep")),
        ("a07", 1, "t1", None),
        ("a07", 2, "t2", None),
        ("a07", 3, "t2", None),
        ("a09", 3, "t3", Some("Bash")),
        ("b04", 1, "t4", Some("Read")),
        ("b05", 1, "t4", None),
    ]
    .map(|(entry, ordinal, id, name)| {
        (
            entry.to_owned(),
            ordinal,
            id.to_owned(),
            name.map(str::to_owned),
        )
    });
    assert_eq!(
        existing_fixture_tools(Harness::ClaudeCode, "fixtures/claude-code/projects"),
        expected
    );
}

#[test]
fn extracted_pi_blocks_equal_every_row_in_fixture_readme() {
    assert_eq!(
        sorted(text_blocks(Path::new("fixtures/sessions")).unwrap()),
        sorted(readme_blocks(include_str!("../fixtures/README.md")))
    );
}

#[test]
fn extracted_claude_code_blocks_equal_every_row_in_fixture_readme() {
    let source = Source {
        harness: Harness::ClaudeCode,
        location: Location::Root("fixtures/claude-code/projects".into()),
    };
    let files = discover(&source).unwrap();
    let blocks = read_blocks(source.harness, &files, &TimeRange::default()).unwrap();
    assert_eq!(
        sorted(blocks),
        sorted(readme_blocks(include_str!(
            "../fixtures/claude-code/README.md"
        )))
    );
}

#[test]
fn extracts_list_form_content() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        blocks
            .iter()
            .any(|b| b.entry_id == "a1" && b.text == "Amber garden plans grow.")
    );
}

#[test]
fn drops_empty_text_from_b4() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        !blocks
            .iter()
            .any(|b| b.entry_id == "b4" && b.kind == Kind::Assistant)
    );
}

#[test]
fn list_elements_must_have_text_type() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("s.jsonl"), r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"assistant","content":[{"type":"thinking","text":"secret"},{"type":"text","text":"visible"}]}}"#).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].text, "visible");
}

#[test]
fn text_after_a_list_element_without_text_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("s.jsonl"), r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"assistant","content":[{"type":"thinking","thinking":"hidden"},{"type":"text","text":"visible"}]}}"#).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 2);
    assert!(
        blocks
            .iter()
            .any(|b| b.text == "visible" && b.kind == Kind::Assistant)
    );
    assert!(
        blocks
            .iter()
            .any(|b| b.text == "hidden" && b.kind == Kind::Thinking)
    );
}

#[test]
fn two_blocks_from_one_entry_are_kept() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    let mut texts: Vec<_> = blocks
        .iter()
        .filter(|b| b.entry_id == "a4")
        .map(|b| b.text.as_str())
        .collect();
    texts.sort();
    assert_eq!(texts, ["Golden garden leaves.", "Silver river stones."]);
}

#[test]
fn opt_in_and_subagent_markers_appear_in_no_block() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    for marker in [
        "markersystem",
        "markerbash",
        "markercustom",
        "markercompaction",
        "markerbranchsummary",
        "markersubagent",
        "markeroldsubagent",
    ] {
        assert!(
            blocks.iter().all(|b| !b
                .text
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word == marker)),
            "{marker}"
        );
    }
}

#[test]
fn neither_subagent_transcript_is_read() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        blocks
            .iter()
            .all(|b| !b.text.contains("markersubagent") && !b.text.contains("markeroldsubagent"))
    );
}

#[test]
fn cutoff_last_line_is_skipped() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(!blocks.iter().any(|b| b.entry_id.starts_with("cut")));
    assert!(blocks.iter().any(|b| b.entry_id == "a15"));
}

#[test]
fn non_assistant_messages_only_extract_text_elements() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("session.jsonl"),
        concat!(
            r#"{"type":"message","id":"u","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":[{"type":"thinking","thinking":"secret"},{"type":"toolCall","name":"read","arguments":{"path":"x"}},{"type":"text","text":"user text"}]}}"#, "\n",
            r#"{"type":"message","id":"r","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"toolResult","content":[{"type":"thinking","thinking":"secret"},{"type":"toolCall","name":"read","arguments":{"path":"x"}},{"type":"text","text":"result text"}]}}"#, "\n",
            r#"{"type":"custom_message","id":"c","timestamp":"2026-01-01T09:00:02.000Z","content":[{"type":"thinking","thinking":"secret"},{"type":"toolCall","name":"read","arguments":{"path":"x"}},{"type":"text","text":"custom text"}]}"#, "\n"
        ),
    ).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    let mut actual: Vec<_> = blocks
        .iter()
        .map(|b| (b.entry_id.as_str(), b.kind, b.text.as_str()))
        .collect();
    actual.sort_by_key(|b| b.0);
    assert_eq!(
        actual,
        [
            ("c", Kind::CustomMessage, "custom text"),
            ("r", Kind::ToolResult, "result text"),
            ("u", Kind::User, "user text")
        ]
    );
}

#[test]
fn system_messages_with_string_or_list_content_produce_no_blocks() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("session.jsonl"),
        concat!(
            r#"{"type":"message","id":"s1","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"system","content":"system string"}}"#, "\n",
            r#"{"type":"message","id":"s2","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"system","content":[{"type":"text","text":"system list"}]}}"#, "\n",
            r#"{"type":"message","id":"u","timestamp":"2026-01-01T09:00:02.000Z","message":{"role":"user","content":"user text"}}"#, "\n"
        ),
    ).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].entry_id, "u");
    assert_eq!(blocks[0].kind, Kind::User);
    assert_eq!(blocks[0].text, "user text");
}

#[test]
fn missing_entry_id_produces_no_blocks() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("session.jsonl"),
        r#"{"type":"message","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":"no id"}}"#,
    ).unwrap();
    assert!(text_blocks(root.path()).unwrap().is_empty());
}

#[test]
fn missing_timestamp_produces_no_blocks() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("session.jsonl"),
        r#"{"type":"message","id":"entry","message":{"role":"assistant","content":"no time"}}"#,
    )
    .unwrap();
    assert!(text_blocks(root.path()).unwrap().is_empty());
}

#[test]
fn filename_without_underscore_is_the_session_id() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("whole-name.jsonl"), r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"user","content":"hello"}}"#).unwrap();
    let blocks = text_blocks(root.path()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].session_id, "whole-name");
}

fn copy_tree(source: &Path, target: &Path) {
    std::fs::create_dir_all(target).unwrap();
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let target = target.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn root_with_space_and_quote_returns_same_blocks() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("session's root");
    copy_tree(Path::new("fixtures/sessions"), &root);
    assert_eq!(
        sorted(text_blocks(&root).unwrap()),
        sorted(text_blocks(Path::new("fixtures/sessions")).unwrap())
    );
}

#[test]
fn empty_directory_error_names_directory() {
    let root = tempfile::tempdir().unwrap();
    let error = text_blocks(root.path()).unwrap_err().to_string();
    assert_eq!(
        error,
        format!("no session files under {}", root.path().display())
    );
}

#[test]
fn missing_root_reports_no_session_files_under_the_given_path() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("missing");
    let error = text_blocks(&root).unwrap_err().to_string();
    assert_eq!(error, format!("no session files under {}", root.display()));
}

#[test]
fn directory_with_folders_but_no_jsonl_error_names_directory() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("project")).unwrap();
    std::fs::write(root.path().join("project/not-a-session.txt"), "x").unwrap();
    let error = text_blocks(root.path()).unwrap_err().to_string();
    assert_eq!(
        error,
        format!("no session files under {}", root.path().display())
    );
}

#[test]
fn extracts_string_form_content() {
    let blocks = text_blocks(Path::new("fixtures/sessions")).unwrap();
    assert!(
        blocks.iter().any(|b| b.entry_id == "a2"
            && b.kind == Kind::User
            && b.text == "Shared garden bridge.")
    );
}

fn timed_session() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("project");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("session.jsonl"), concat!(
        r#"{"type":"message","id":"before","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"one"}}"#, "\n",
        r#"{"type":"message","id":"on","timestamp":"2026-01-01T09:00:02.000Z","message":{"role":"assistant","content":[{"type":"text","text":"two"},{"type":"thinking","thinking":"thought"},{"type":"toolCall","name":"read"}]}}"#, "\n",
        r#"{"type":"custom_message","id":"after","timestamp":"2026-01-01T09:00:03.000Z","content":"three"}"#, "\n",
    )).unwrap();
    root
}

#[test]
fn since_keeps_entries_on_the_bound_and_after_it() {
    let root = timed_session();
    let range = TimeRange {
        since: Some(time::since("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
        until: None,
    };
    let blocks = sorted(
        read_blocks(
            Harness::Pi,
            &discover(&source(root.path())).unwrap(),
            &range,
        )
        .unwrap(),
    );
    let ids: Vec<_> = blocks.iter().map(|block| block.entry_id.as_str()).collect();
    assert_eq!(ids, ["after", "on", "on", "on"]);
}

#[test]
fn until_drops_entries_on_the_bound_and_after_it() {
    let root = timed_session();
    let range = TimeRange {
        since: None,
        until: Some(time::until("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
    };
    let blocks = read_blocks(
        Harness::Pi,
        &discover(&source(root.path())).unwrap(),
        &range,
    )
    .unwrap();
    let ids: Vec<_> = blocks.iter().map(|block| block.entry_id.as_str()).collect();
    assert_eq!(ids, ["before"]);
}

#[test]
fn both_bounds_keep_only_blocks_in_the_half_open_interval() {
    let root = timed_session();
    let range = TimeRange {
        since: Some(time::since("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
        until: Some(time::until("2026-01-01T09:00:03Z", &jiff::tz::TimeZone::UTC).unwrap()),
    };
    let blocks = read_blocks(
        Harness::Pi,
        &discover(&source(root.path())).unwrap(),
        &range,
    )
    .unwrap();
    assert_eq!(blocks.len(), 3);
    assert!(blocks.iter().all(|block| block.entry_id == "on"));
}

#[test]
fn reversed_or_equal_bounds_give_no_blocks_without_an_error() {
    let root = timed_session();
    for until in ["2026-01-01T09:00:01Z", "2026-01-01T09:00:02Z"] {
        let range = TimeRange {
            since: Some(time::since("2026-01-01T09:00:02Z", &jiff::tz::TimeZone::UTC).unwrap()),
            until: Some(time::until(until, &jiff::tz::TimeZone::UTC).unwrap()),
        };
        assert!(
            read_blocks(
                Harness::Pi,
                &discover(&source(root.path())).unwrap(),
                &range
            )
            .unwrap()
            .is_empty()
        );
    }
}

#[test]
fn empty_file_list_gives_no_blocks() {
    assert_eq!(
        read_blocks(Harness::Pi, &[], &TimeRange::default()).unwrap(),
        vec![]
    );
}

#[test]
fn quoted_listed_path_is_read_literally() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("it's ') broken");
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("stamp_quoted-id.jsonl");
    std::fs::write(&path, r#"{"type":"message","id":"x","timestamp":"t","message":{"role":"user","content":"hello"}}"#).unwrap();
    let file = SessionFile {
        path,
        session_id: "quoted-id".into(),
        project_dir: Some("it's ') broken".into()),
        parent: None,
    };
    let blocks = read_blocks(Harness::Pi, &[file], &TimeRange::default()).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].session_id, "quoted-id");
}
