use std::path::{Path, PathBuf};

use rutter::block::Kind::{self, *};
use rutter::harness::{EntryKind, FileRead, Harness, Role, Row, SessionRow};
use rutter::scope::{Location, SessionFile, Source, list};

const FIRST: &str = "11111111-0000-4000-8000-000000000001";
const SECOND: &str = "22222222-0000-4000-8000-000000000002";

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/claude-code/projects")
}

#[derive(Debug, PartialEq, Eq)]
struct EntryRow {
    id: String,
    parent_id: Option<String>,
    timestamp: String,
    role: Option<Role>,
    boundary: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
struct BlockRow {
    id: String,
    timestamp: String,
    ordinal: u32,
    kind: Kind,
    text: String,
}

struct FileRows {
    file: SessionFile,
    entries: Vec<EntryRow>,
    blocks: Vec<BlockRow>,
    session: Option<SessionRow>,
}

fn read(file: SessionFile) -> FileRows {
    let mut entries = Vec::new();
    let mut blocks = Vec::new();
    let FileRead::Read { session } = Harness::ClaudeCode
        .read(&file.path, |row| match row {
            Row::Entry(entry) => entries.push(EntryRow {
                id: entry.id.to_owned(),
                parent_id: entry.parent_id.map(str::to_owned),
                timestamp: entry.timestamp.to_owned(),
                role: match entry.kind {
                    EntryKind::Message(role) => Some(role),
                    _ => None,
                },
                boundary: match entry.kind {
                    EntryKind::Boundary(boundary) => Some(format!("{boundary:?}")),
                    _ => None,
                },
            }),
            Row::Block(block) => blocks.push(BlockRow {
                id: block.entry_id.to_owned(),
                timestamp: block.timestamp.to_owned(),
                ordinal: block.ordinal,
                kind: block.kind,
                text: block.text.to_owned(),
            }),
        })
        .unwrap()
    else {
        panic!("missing {}", file.path.display())
    };
    FileRows {
        file,
        entries,
        blocks,
        session,
    }
}

struct Reads(Vec<FileRows>);

impl Reads {
    fn entries(&self) -> impl Iterator<Item = &EntryRow> {
        self.0.iter().flat_map(|rows| &rows.entries)
    }
    fn blocks(&self) -> impl Iterator<Item = &BlockRow> {
        self.0.iter().flat_map(|rows| &rows.blocks)
    }
    fn entry(&self, id: &str) -> &EntryRow {
        let mut entries = self.entries().filter(|entry| entry.id == id);
        let entry = entries.next().unwrap();
        assert!(entries.next().is_none());
        entry
    }
    fn sessions(&self) -> impl Iterator<Item = (&SessionFile, &SessionRow)> {
        self.0
            .iter()
            .filter_map(|rows| Some((&rows.file, rows.session.as_ref()?)))
    }
}

fn run(root: &Path) -> Reads {
    let mut files = list(&Source {
        harness: Harness::ClaudeCode,
        location: Location::Root(root.to_path_buf()),
    })
    .unwrap();
    files.retain(|file| file.parent.is_none());
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    Reads(files.into_iter().map(read).collect())
}

fn fixtures() -> Reads {
    run(&fixture_root())
}

fn texts(kind: Kind, id: &str) -> Vec<String> {
    fixtures()
        .blocks()
        .filter(|block| block.kind == kind && block.id == id)
        .map(|block| block.text.clone())
        .collect()
}

fn block_count(id: &str) -> usize {
    fixtures().blocks().filter(|block| block.id == id).count()
}

fn parent_of(id: &str) -> Option<String> {
    fixtures().entry(id).parent_id.clone()
}

fn role_of(id: &str) -> Option<Role> {
    fixtures().entry(id).role
}

fn parents(rows: &Reads) -> Vec<(&str, Option<&str>)> {
    rows.entries()
        .map(|entry| (entry.id.as_str(), entry.parent_id.as_deref()))
        .collect()
}

#[test]
fn user_entry_with_string_content_gives_one_user_block() {
    assert_eq!(texts(User, "a01"), ["Plan the harbor garden."]);
}

#[test]
fn user_entry_with_text_list_gives_one_block_per_text_in_order_and_skips_images() {
    assert_eq!(
        texts(User, "a11"),
        ["Garden list first.", "Garden list second."]
    );
}

#[test]
fn assistant_text_element_gives_an_assistant_block() {
    assert_eq!(texts(Assistant, "a02"), ["Bright garden lantern."]);
}

#[test]
fn thinking_element_gives_a_thinking_block() {
    assert_eq!(texts(Thinking, "a03"), ["Consider harbor routes."]);
}

#[test]
fn empty_thinking_gives_no_block() {
    assert_eq!(texts(Thinking, "a03").len(), 1);
}

#[test]
fn tool_use_element_gives_a_tool_call_block_of_name_and_input() {
    assert_eq!(
        texts(ToolCall, "a03"),
        [
            r#"Read {"path":"harbor map"}"#,
            r#"Grep {"pattern":"garden"}"#
        ]
    );
}

#[test]
fn blocks_of_one_entry_are_ordered_by_ordinal_in_content_order() {
    let rows = fixtures();
    let actual: Vec<_> = rows
        .blocks()
        .filter(|block| block.id == "a09")
        .map(|block| (block.ordinal, block.kind, block.text.as_str()))
        .collect();
    assert_eq!(
        actual,
        [
            (1, Thinking, "Quiet harbor thought."),
            (2, Assistant, "Garden answer."),
            (3, ToolCall, r#"Bash {"command":"ls"}"#),
        ]
    );
}

#[test]
fn tool_results_of_string_and_list_content_give_one_block_per_text_in_order() {
    assert_eq!(
        texts(ToolResult, "a07"),
        [
            "Harbor map result.",
            "Garden grep result.",
            "Second garden line."
        ]
    );
}

#[test]
fn meta_user_string_gives_a_custom_message_and_no_user_block() {
    assert_eq!(texts(CustomMessage, "a10"), ["Harbor meta note."]);
    assert!(texts(User, "a10").is_empty());
}

#[test]
fn meta_user_list_gives_a_custom_message_per_text() {
    assert_eq!(texts(CustomMessage, "b03"), ["Garden meta list."]);
}

#[test]
fn compact_summary_gives_no_block() {
    assert_eq!(block_count("a18"), 0);
}

#[test]
fn compact_boundary_is_a_compaction_and_other_system_lines_are_not() {
    let rows = fixtures();
    assert_eq!(
        rows.entry("a17").boundary.as_deref(),
        Some("Compaction { first_kept: None }")
    );
    for id in ["a16", "a18", "b09"] {
        assert_eq!(rows.entry(id).boundary, None, "{id}");
    }
}

#[test]
fn compact_boundary_names_the_entry_that_holds_its_preserved_head_line() {
    let rows = trace(
        [
            r#"{"type":"user","uuid":"u","parentUuid":null,"timestamp":"2026-01-03T09:00:01.000Z","cwd":"/w","message":{"content":"old"}}"#,
            r#"{"type":"assistant","uuid":"r1","parentUuid":"u","timestamp":"2026-01-03T09:00:02.000Z","cwd":"/w","message":{"id":"m","content":[{"type":"text","text":"one"}]}}"#,
            r#"{"type":"assistant","uuid":"r2","parentUuid":"r1","timestamp":"2026-01-03T09:00:03.000Z","cwd":"/w","message":{"id":"m","content":[{"type":"text","text":"two"}]}}"#,
            r#"{"type":"system","subtype":"compact_boundary","uuid":"cb","parentUuid":null,"logicalParentUuid":"r2","timestamp":"2026-01-03T09:00:04.000Z","cwd":"/w","compactMetadata":{"trigger":"auto","preservedSegment":{"headUuid":"r2","anchorUuid":"s","tailUuid":"r2"}}}"#,
            r#"{"type":"system","subtype":"informational","uuid":"i","parentUuid":"cb","timestamp":"2026-01-03T09:00:05.000Z","cwd":"/w","compactMetadata":{"preservedSegment":{"headUuid":"u"}}}"#,
        ]
        .join("\n"),
    )
    .0;
    let entries: Vec<_> = rows.iter().filter(|row| row.ends_with(".000Z")).collect();
    assert_eq!(
        entries,
        [
            "u None Message(User) 2026-01-03T09:00:01.000Z",
            "r1 Some(\"u\") Message(Assistant) 2026-01-03T09:00:02.000Z",
            "cb Some(\"r1\") Boundary(Compaction { first_kept: Some(\"r1\") }) 2026-01-03T09:00:04.000Z",
            "i Some(\"cb\") Other 2026-01-03T09:00:05.000Z",
        ]
    );
}

#[test]
fn an_api_error_reply_gives_error_blocks_in_place_of_assistant_text() {
    let rows = trace(
        [
            r#"{"type":"user","uuid":"u","parentUuid":null,"timestamp":"2026-01-03T09:00:01.000Z","cwd":"/w","message":{"content":"go on"}}"#,
            r#"{"type":"assistant","uuid":"e","parentUuid":"u","timestamp":"2026-01-03T09:00:02.000Z","cwd":"/w","isApiErrorMessage":true,"error":"server_error","message":{"id":"m-e","model":"<synthetic>","role":"assistant","content":[{"type":"text","text":"API Error: Can't reach the API server"}]}}"#,
            r#"{"type":"assistant","uuid":"ok","parentUuid":"u","timestamp":"2026-01-03T09:00:03.000Z","cwd":"/w","message":{"id":"m-ok","role":"assistant","content":[{"type":"text","text":"Answer."}]}}"#,
        ]
        .join("\n"),
    )
    .0;
    assert_eq!(
        rows,
        [
            "u 2026-01-03T09:00:01.000Z 1 user: go on",
            "e 2026-01-03T09:00:02.000Z 1 error: API Error: Can't reach the API server",
            "ok 2026-01-03T09:00:03.000Z 1 assistant: Answer.",
            "u None Message(User) 2026-01-03T09:00:01.000Z",
            "e Some(\"u\") Message(Assistant) 2026-01-03T09:00:02.000Z",
            "ok Some(\"u\") Message(Assistant) 2026-01-03T09:00:03.000Z",
        ]
    );
}

#[test]
fn queued_command_in_prompt_mode_gives_a_user_block() {
    assert_eq!(texts(User, "a12"), ["Queued harbor question."]);
}

#[test]
fn queued_command_in_other_mode_or_with_own_meta_gives_a_custom_message() {
    assert_eq!(texts(CustomMessage, "a13"), ["markerqueuedother"]);
    assert_eq!(texts(CustomMessage, "a14"), ["markerqueuedmeta"]);
    assert!(texts(User, "a13").is_empty());
    assert!(texts(User, "a14").is_empty());
}

#[test]
fn queued_command_with_a_list_prompt_and_other_attachments_give_no_block() {
    assert_eq!(block_count("b06"), 0);
    assert_eq!(block_count("a15"), 0);
}

#[test]
fn system_entries_and_image_only_entries_give_no_block() {
    assert_eq!(block_count("a16"), 0);
    assert_eq!(block_count("a17"), 0);
    assert_eq!(block_count("b07"), 0);
    assert_eq!(block_count("b09"), 0);
}

#[test]
fn marker_texts_that_are_not_blocks_are_never_found() {
    let rows = fixtures();
    for marker in [
        "markersystem",
        "markerattachment",
        "markersummary",
        "markerblob",
        "markersubagent",
        "markerqueuedlist",
    ] {
        assert!(
            !rows.blocks().any(|block| block.text.contains(marker)),
            "{marker}"
        );
    }
}

#[test]
fn incomplete_last_line_is_ignored() {
    let rows = fixtures();
    let first = rows
        .0
        .iter()
        .find(|rows| rows.file.session_id == FIRST)
        .unwrap();
    assert!(!first.blocks.iter().any(|block| block.id == "a21"));
}

#[test]
fn reply_lines_with_one_message_id_are_one_entry() {
    let rows = fixtures();
    let first = rows
        .0
        .iter()
        .find(|rows| rows.file.session_id == FIRST)
        .unwrap();
    let mut entries: Vec<_> = first.entries.iter().collect();
    entries.sort_unstable_by_key(|entry| &entry.timestamp);
    let all: Vec<_> = entries.iter().map(|entry| &entry.id).cloned().collect();
    let expected: Vec<String> = (1..=20)
        .filter(|n| ![4, 5, 6, 8].contains(n))
        .map(|n| format!("a{n:02}"))
        .collect();
    assert_eq!(all, expected);
}

#[test]
fn parent_id_comes_from_parent_uuid_and_is_null_for_a_root() {
    assert_eq!(parent_of("a02").as_deref(), Some("a01"));
    assert_eq!(parent_of("a01"), None);
}

#[test]
fn parent_id_falls_back_to_logical_parent_uuid_after_a_compaction() {
    assert_eq!(parent_of("a17").as_deref(), Some("a16"));
}

#[test]
fn parallel_tool_results_form_one_child_of_the_reply() {
    let rows = fixtures();
    let children: Vec<_> = rows
        .entries()
        .filter(|entry| entry.parent_id.as_deref() == Some("a03"))
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(children, ["a07"]);
    assert_eq!(parent_of("a09").as_deref(), Some("a07"));
}

#[test]
fn assistant_entries_have_the_assistant_role() {
    assert_eq!(role_of("a02"), Some(Role::Assistant));
    assert_eq!(role_of("a09"), Some(Role::Assistant));
}

#[test]
fn user_entries_with_text_have_the_user_role() {
    assert_eq!(role_of("a01"), Some(Role::User));
    assert_eq!(role_of("a11"), Some(Role::User));
    assert_eq!(role_of("b07"), Some(Role::User));
}

#[test]
fn queued_command_the_user_wrote_has_the_user_role() {
    assert_eq!(role_of("a12"), Some(Role::User));
}

#[test]
fn entries_the_session_does_not_count_have_a_null_role() {
    for id in [
        "a07", "a10", "b03", "a13", "a14", "a15", "a16", "a17", "a18", "b06", "b09",
    ] {
        assert_eq!(role_of(id), None, "{id}");
    }
}

#[test]
fn sessions_started_is_the_earliest_entry_timestamp() {
    let rows = fixtures();
    let actual: Vec<_> = rows
        .sessions()
        .map(|(file, session)| {
            (
                file.path.file_stem().unwrap().to_str().unwrap(),
                session.started.as_str(),
            )
        })
        .collect();
    assert_eq!(
        actual,
        [
            (FIRST, "2026-01-01T09:00:01.000Z"),
            (SECOND, "2026-01-02T09:00:01.000Z")
        ]
    );
}

#[test]
fn sessions_cwd_is_that_of_the_earliest_entry_even_when_the_directory_changes_later() {
    let rows = fixtures();
    let cwds: Vec<_> = rows.sessions().map(|(_, row)| row.cwd.as_str()).collect();
    assert_eq!(cwds, ["/Users/me/proj-a", "/Users/me/proj-b"]);
}

#[test]
fn sessions_name_is_the_custom_title_before_the_ai_title() {
    let rows = fixtures();
    assert_eq!(
        rows.sessions().next().unwrap().1.name.as_deref(),
        Some("Harbor planning")
    );
}

#[test]
fn sessions_name_is_the_ai_title_when_there_is_no_custom_title() {
    let rows = fixtures();
    assert_eq!(
        rows.sessions().nth(1).unwrap().1.name.as_deref(),
        Some("Garden survey")
    );
}

fn write_session(root: &Path, folder: &str, name: &str, lines: &[&str]) {
    let directory = root.join(folder);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join(name), lines.join("\n")).unwrap();
}

const ENTRY: &str = r#"{"type":"user","uuid":"x1","parentUuid":null,"timestamp":"2026-01-03T09:00:00.000Z","sessionId":"s","cwd":"/w","message":{"role":"user","content":"hello"}}"#;

#[test]
fn a_file_without_an_entry_gives_no_sessions_row() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "p",
        "empty.jsonl",
        &[r#"{"type":"custom-title","customTitle":"Lonely","sessionId":"s"}"#],
    );
    write_session(root.path(), "p", "full.jsonl", &[ENTRY]);
    let rows = run(root.path());
    let files: Vec<_> = rows.sessions().map(|(file, _)| file).collect();
    assert_eq!(files.len(), 1);
    assert!(files[0].path.ends_with("full.jsonl"));
}

fn name_of(lines: &[&str]) -> Option<String> {
    let root = tempfile::tempdir().unwrap();
    write_session(root.path(), "p", "s.jsonl", lines);
    let rows = run(root.path());
    let sessions: Vec<_> = rows.sessions().map(|(_, session)| session).collect();
    assert_eq!(sessions.len(), 1);
    sessions[0].name.clone()
}

#[test]
fn sessions_name_is_null_without_a_title_or_with_an_empty_one() {
    assert_eq!(name_of(&[ENTRY]), None);
    assert_eq!(
        name_of(&[
            ENTRY,
            r#"{"type":"custom-title","customTitle":"","sessionId":"s"}"#
        ]),
        None
    );
}

#[test]
fn sessions_name_is_the_custom_title_written_last() {
    assert_eq!(
        name_of(&[
            r#"{"type":"custom-title","customTitle":"Zebra notes","sessionId":"s"}"#,
            ENTRY,
            r#"{"type":"custom-title","customTitle":"Final name","sessionId":"s"}"#,
        ])
        .as_deref(),
        Some("Final name")
    );
}

#[test]
fn a_quote_in_a_path_does_not_break_the_file_list() {
    let root = tempfile::tempdir().unwrap();
    write_session(root.path(), "it's", "q.jsonl", &[ENTRY]);
    let rows = run(root.path());
    assert_eq!(
        rows.blocks()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>(),
        ["hello"]
    );
}

#[test]
fn all_blocks_of_the_fixtures_are_the_ones_the_readme_lists() {
    let readme = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/claude-code/README.md"),
    )
    .unwrap();
    let expected: Vec<[String; 5]> = readme
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            let cells: Vec<&str> = line
                .trim_matches('|')
                .split(" | ")
                .map(|cell| cell.trim().trim_matches('`'))
                .collect();
            [cells[0], cells[1], cells[2], cells[3], cells[5]].map(str::to_owned)
        })
        .collect();
    let rows = fixtures();
    let mut actual = Vec::new();
    for file in &rows.0 {
        let mut blocks: Vec<_> = file.blocks.iter().collect();
        blocks.sort_unstable_by_key(|block| (&block.timestamp, block.ordinal));
        actual.extend(blocks.into_iter().map(|block| {
            [
                file.file.session_id.clone(),
                block.id.clone(),
                block.timestamp.clone(),
                block.kind.to_string(),
                block.text.clone(),
            ]
        }));
    }
    assert_eq!(actual, expected);
}

fn message_line(
    id: &str,
    parent: Option<&str>,
    role: &str,
    mid: Option<&str>,
    content: serde_json::Value,
    second: u8,
) -> String {
    serde_json::json!({
        "type": role, "uuid": id, "parentUuid": parent,
        "timestamp": format!("2026-01-03T09:00:{second:02}.000Z"), "cwd": "/w",
        "message": {"id": mid, "content": content}
    })
    .to_string()
}

fn message_file(lines: &[String]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    write_session(root.path(), "p", "s.jsonl", &lines);
    root
}

#[test]
fn interleaved_reply_lines_keep_file_order_despite_tied_and_decreasing_timestamps() {
    use serde_json::json;
    let root = message_file(&[
        message_line(
            "head",
            None,
            "assistant",
            Some("m"),
            json!([{"type":"thinking","thinking":"first"}]),
            3,
        ),
        message_line(
            "call1",
            Some("head"),
            "assistant",
            Some("m"),
            json!([{"type":"tool_use","id":"t1","name":"Read","input":{}}]),
            3,
        ),
        message_line(
            "result1",
            Some("call1"),
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"t1","content":"one"}]),
            4,
        ),
        "not valid JSON with \"uuid\"".into(),
        message_line(
            "call2",
            Some("result1"),
            "assistant",
            Some("m"),
            json!([{"type":"tool_use","id":"t2","name":"Grep","input":{}}]),
            1,
        ),
        message_line(
            "result2",
            Some("call2"),
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"t2","content":"two"}]),
            2,
        ),
    ]);
    let rows = run(root.path());
    let mut ordered: Vec<_> = rows.blocks().collect();
    ordered.sort_unstable_by_key(|block| (&block.id, block.ordinal));
    let actual: Vec<_> = ordered
        .iter()
        .map(|b| (b.id.as_str(), b.timestamp.as_str(), b.text.as_str()))
        .collect();
    assert_eq!(
        actual,
        [
            ("head", "2026-01-03T09:00:03.000Z", "first"),
            ("head", "2026-01-03T09:00:03.000Z", "Read {}"),
            ("head", "2026-01-03T09:00:03.000Z", "Grep {}"),
            ("result1", "2026-01-03T09:00:04.000Z", "one"),
            ("result1", "2026-01-03T09:00:04.000Z", "two"),
        ]
    );
    assert_eq!(parents(&rows), [("head", None), ("result1", Some("head"))]);
}

#[test]
fn results_use_arrival_order_and_the_reply_parent_not_their_raw_parents() {
    use serde_json::json;
    let root = message_file(&[
        message_line(
            "reply",
            None,
            "assistant",
            Some("m"),
            json!([
                {"type":"tool_use","id":"t1","name":"One","input":{}},
                {"type":"tool_use","id":"t2","name":"Two","input":{}}
            ]),
            1,
        ),
        message_line(
            "second",
            None,
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"t2","content":[{"type":"text","text":"second first"},{"type":"text","text":"second next"}]}]),
            3,
        ),
        message_line(
            "first",
            Some("absent"),
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"t1","content":"first last"}]),
            2,
        ),
    ]);
    let rows = run(root.path());
    let texts: Vec<_> = rows
        .blocks()
        .filter(|block| block.id == "second")
        .map(|block| block.text.as_str())
        .collect();
    assert_eq!(texts, ["second first", "second next", "first last"]);
    assert_eq!(rows.entry("second").parent_id.as_deref(), Some("reply"));
}

#[test]
fn assistant_lines_without_message_ids_and_unmatched_results_stay_separate() {
    use serde_json::json;
    let root = message_file(&[
        message_line(
            "a",
            None,
            "assistant",
            None,
            json!([{"type":"tool_use","id":"t","name":"Read","input":{}}]),
            1,
        ),
        message_line(
            "b",
            Some("a"),
            "assistant",
            None,
            json!([{"type":"text","text":"retry"}]),
            2,
        ),
        message_line(
            "r",
            Some("b"),
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"t","content":"unmatched"}]),
            3,
        ),
        message_line(
            "s",
            Some("r"),
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"missing","content":"also unmatched"}]),
            4,
        ),
    ]);
    let rows = run(root.path());
    assert_eq!(
        parents(&rows),
        [
            ("a", None),
            ("b", Some("a")),
            ("r", Some("b")),
            ("s", Some("r"))
        ]
    );
    assert_eq!(rows.entry("a").role, Some(Role::Assistant));
    assert_eq!(rows.entry("b").role, Some(Role::Assistant));
}

#[test]
fn an_attachment_between_results_and_the_next_reply_keeps_its_own_entry() {
    use serde_json::json;
    let root = message_file(&[
        message_line("reply", None, "assistant", Some("m"), json!([{"type":"tool_use","id":"t","name":"Read","input":{}}]), 1),
        message_line("result", Some("reply"), "user", None, json!([{"type":"tool_result","tool_use_id":"t","content":"done"}]), 2),
        json!({"type":"attachment","uuid":"note","parentUuid":"result","timestamp":"2026-01-03T09:00:03.000Z","cwd":"/w","attachment":{"type":"queued_command","commandMode":"task-notification","prompt":"notice"}}).to_string(),
        message_line("next", Some("note"), "assistant", Some("next"), json!([{"type":"text","text":"answer"}]), 4),
    ]);
    let rows = run(root.path());
    assert_eq!(
        parents(&rows),
        [
            ("reply", None),
            ("result", Some("reply")),
            ("note", Some("result")),
            ("next", Some("note"))
        ]
    );
    let notes: Vec<_> = rows
        .blocks()
        .filter(|block| block.id == "note")
        .map(|block| (block.kind, block.text.as_str()))
        .collect();
    assert_eq!(notes, [(CustomMessage, "notice")]);
}

#[test]
fn two_user_prompts_after_one_reply_remain_a_real_fork() {
    use serde_json::json;
    let root = message_file(&[
        message_line(
            "reply",
            None,
            "assistant",
            Some("m"),
            json!([{"type":"text","text":"answer"}]),
            1,
        ),
        message_line(
            "left",
            Some("reply"),
            "user",
            None,
            json!("first prompt"),
            2,
        ),
        message_line(
            "right",
            Some("reply"),
            "user",
            None,
            json!("edited prompt"),
            3,
        ),
    ]);
    let rows = run(root.path());
    let children: Vec<_> = rows
        .entries()
        .filter(|entry| entry.parent_id.as_deref() == Some("reply"))
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(children, ["left", "right"]);
}

#[test]
fn no_entry_is_its_own_parent() {
    assert!(
        fixtures()
            .entries()
            .all(|entry| entry.parent_id.as_deref() != Some(entry.id.as_str()))
    );
}

#[test]
fn entry_ids_are_unique_within_each_file() {
    for rows in fixtures().0 {
        let mut seen = std::collections::HashSet::new();
        assert!(
            rows.entries
                .iter()
                .all(|entry| seen.insert(entry.id.as_str()))
        );
    }
}

#[test]
fn every_nonnull_parent_is_an_entry_in_the_same_file() {
    for rows in fixtures().0 {
        let ids: std::collections::HashSet<_> =
            rows.entries.iter().map(|entry| entry.id.as_str()).collect();
        assert!(rows.entries.iter().all(|entry| {
            entry
                .parent_id
                .as_deref()
                .is_none_or(|parent| ids.contains(parent))
        }));
    }
}

#[test]
fn a_parent_line_absent_from_the_file_gives_a_null_parent() {
    let root = message_file(&[message_line(
        "orphan",
        Some("absent"),
        "user",
        None,
        serde_json::json!("prompt"),
        1,
    )]);
    assert_eq!(parents(&run(root.path())), [("orphan", None)]);
}

#[test]
fn a_forward_parent_resolves_to_the_head_of_its_unit() {
    use serde_json::json;
    let root = message_file(&[
        message_line(
            "attachment",
            Some("part"),
            "attachment",
            None,
            json!(null),
            3,
        ),
        message_line("reply", None, "assistant", Some("m"), json!("head"), 1),
        message_line(
            "part",
            Some("reply"),
            "assistant",
            Some("m"),
            json!("tail"),
            2,
        ),
    ]);
    assert_eq!(
        parents(&run(root.path())),
        [("attachment", Some("reply")), ("reply", None)]
    );
}

#[test]
fn only_the_first_tool_result_decides_which_reply_it_answers() {
    use serde_json::json;
    let root = message_file(&[
        message_line(
            "reply",
            None,
            "assistant",
            Some("m"),
            json!([
                {"type":"tool_use","id":"call","name":"Read","input":{}}
            ]),
            1,
        ),
        message_line(
            "unknown-first",
            Some("reply"),
            "user",
            None,
            json!([
                {"type":"tool_result","tool_use_id":"missing","content":"unknown"},
                {"type":"tool_result","tool_use_id":"call","content":"later result"}
            ]),
            2,
        ),
        message_line(
            "matched",
            Some("reply"),
            "user",
            None,
            json!([{"type":"tool_result","tool_use_id":"call","content":"known"}]),
            4,
        ),
    ]);
    let rows = run(root.path());
    let mut ids: Vec<_> = rows.entries().map(|entry| entry.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["matched", "reply", "unknown-first"]);
}

#[test]
fn message_and_tool_call_keys_are_scoped_to_their_file() {
    use serde_json::json;
    let root = tempfile::tempdir().unwrap();
    for (file, head) in [("one.jsonl", "one"), ("two.jsonl", "two")] {
        let lines = [
            message_line(
                head,
                None,
                "assistant",
                Some("same-message"),
                json!([{"type":"tool_use","id":"same-call","name":"Read","input":{}}]),
                1,
            ),
            message_line(
                "result",
                Some(head),
                "user",
                None,
                json!([{"type":"tool_result","tool_use_id":"same-call","content":"done"}]),
                2,
            ),
        ];
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        write_session(root.path(), "p", file, &lines);
    }
    let rows = run(root.path());
    let parents: Vec<_> = rows
        .entries()
        .filter(|entry| entry.id == "result")
        .map(|entry| entry.parent_id.as_deref())
        .collect();
    assert_eq!(parents, [Some("one"), Some("two")]);
}

#[test]
fn grouping_messages_preserves_every_block_text_and_kind() {
    let root = tempfile::tempdir().unwrap();
    for file in list(&Source {
        harness: Harness::ClaudeCode,
        location: Location::Root(fixture_root()),
    })
    .unwrap()
    .into_iter()
    .filter(|file| file.parent.is_none())
    {
        let source = std::fs::read_to_string(&file.path).unwrap();
        let lines: Vec<String> = source
            .lines()
            .filter_map(|line| {
                let mut value: serde_json::Value = serde_json::from_str(line).ok()?;
                if let Some(message) = value
                    .get_mut("message")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    message.remove("id");
                }
                Some(value.to_string())
            })
            .collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        write_session(
            root.path(),
            "p",
            file.path.file_name().unwrap().to_str().unwrap(),
            &lines,
        );
    }
    fn kind_text(rows: &Reads) -> Vec<(String, &str)> {
        let mut texts: Vec<_> = rows
            .blocks()
            .map(|block| (block.kind.to_string(), block.text.as_str()))
            .collect();
        texts.sort_unstable();
        texts
    }
    assert_eq!(kind_text(&fixtures()), kind_text(&run(root.path())));
}

#[test]
fn only_text_elements_of_a_list_tool_result_give_blocks() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "p",
        "s.jsonl",
        &[
            r#"{"type":"user","uuid":"r1","parentUuid":null,"timestamp":"2026-01-03T09:00:00.000Z","sessionId":"s","cwd":"/w","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t","content":[{"type":"image","text":"imagetext"},{"type":"text","text":"kept"},{"type":"tool_reference","text":"referencetext"}]}]}}"#,
        ],
    );
    let rows = run(root.path());
    assert_eq!(
        rows.blocks()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>(),
        ["kept"]
    );
}

#[test]
fn an_attachment_of_another_type_with_a_prompt_gives_no_block() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "p",
        "s.jsonl",
        &[
            r#"{"type":"attachment","uuid":"t1","parentUuid":null,"timestamp":"2026-01-03T09:00:00.000Z","sessionId":"s","cwd":"/w","attachment":{"type":"prompt_snapshot","prompt":"snapshottext","commandMode":"prompt"}}"#,
        ],
    );
    let rows = run(root.path());
    assert_eq!(rows.blocks().count(), 0);
    assert_eq!(rows.entries().count(), 1);
    assert_eq!(rows.entry("t1").role, None);
}

#[test]
fn blocks_of_an_entry_follow_the_lines_before_the_elements_of_a_line() {
    let root = tempfile::tempdir().unwrap();
    write_session(
        root.path(),
        "p",
        "s.jsonl",
        &[
            r#"{"type":"assistant","uuid":"m1","parentUuid":null,"timestamp":"2026-01-03T09:00:00.000Z","sessionId":"s","cwd":"/w","message":{"id":"msg_order","role":"assistant","content":[{"type":"text","text":"one"},{"type":"text","text":"two"}]}}"#,
            r#"{"type":"assistant","uuid":"m2","parentUuid":"m1","timestamp":"2026-01-03T09:00:01.000Z","sessionId":"s","cwd":"/w","message":{"id":"msg_order","role":"assistant","content":[{"type":"text","text":"three"}]}}"#,
        ],
    );
    let rows = run(root.path());
    let texts: Vec<_> = rows
        .blocks()
        .filter(|block| block.id == "m1")
        .map(|block| block.text.as_str())
        .collect();
    assert_eq!(texts, ["one", "two", "three"]);
}

fn all_files() -> Vec<rutter::scope::SessionFile> {
    rutter::scope::list_nested(&Source {
        harness: Harness::ClaudeCode,
        location: Location::Root(fixture_root()),
    })
    .unwrap()
}

const NESTED_ID: &str = "11111111-0000-4000-8000-000000000001/subagents/agent-a1b2c3";

fn nested() -> FileRows {
    let mut files = all_files()
        .into_iter()
        .filter(|file| file.session_id == NESTED_ID);
    let rows = read(files.next().unwrap());
    assert!(files.next().is_none());
    rows
}

#[test]
fn nested_file_gives_its_sidechain_entries_under_the_nested_id() {
    let rows = nested();
    let expected = [
        ("s01", None, "2026-01-01T09:00:30.000Z", Role::User),
        (
            "s02",
            Some("s01"),
            "2026-01-01T09:00:31.000Z",
            Role::Assistant,
        ),
    ]
    .map(|(id, parent_id, timestamp, role)| EntryRow {
        id: id.into(),
        parent_id: parent_id.map(Into::into),
        timestamp: timestamp.into(),
        role: Some(role),
        boundary: None,
    });
    assert_eq!(rows.file.session_id, NESTED_ID);
    assert_eq!(rows.entries, expected);
}

#[test]
fn nested_file_gives_its_marker_blocks_under_the_nested_id() {
    let rows = nested();
    let actual: Vec<_> = rows
        .blocks
        .iter()
        .map(|block| {
            (
                block.id.as_str(),
                block.ordinal,
                block.kind,
                block.text.as_str(),
            )
        })
        .collect();
    assert_eq!(rows.file.session_id, NESTED_ID);
    assert_eq!(
        actual,
        [
            ("s01", 1, User, "markersubagent harbor"),
            ("s02", 1, Assistant, "markersubagent garden")
        ]
    );
}

#[test]
fn nested_sidechain_only_file_gives_a_sessions_row_with_its_first_entry_time_and_cwd() {
    let rows = nested();
    assert_eq!(rows.file.session_id, NESTED_ID);
    assert_eq!(
        rows.session.unwrap(),
        SessionRow {
            started: "2026-01-01T09:00:30.000Z".into(),
            cwd: "/Users/me/proj-a".into(),
            name: None,
        }
    );
}

#[test]
fn nested_file_is_a_session_apart_from_its_parent_although_both_carry_one_session_id() {
    let rows = Reads(all_files().into_iter().map(read).collect());
    let mut ids: Vec<_> = rows
        .sessions()
        .map(|(file, _)| file.session_id.as_str())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, [FIRST, NESTED_ID, SECOND]);
}

#[test]
fn nested_file_summary_has_the_nested_id_counts_and_last_entry() {
    let rows = nested();
    let session = rows.session.unwrap();
    assert_eq!(rows.file.session_id, NESTED_ID);
    assert_eq!(session.started, "2026-01-01T09:00:30.000Z");
    assert_eq!(session.cwd, "/Users/me/proj-a");
    let count = |role| {
        rows.entries
            .iter()
            .filter(|entry| entry.role == Some(role))
            .count()
    };
    assert_eq!(count(Role::User), 1);
    assert_eq!(count(Role::Assistant), 1);
    let last = rows
        .entries
        .iter()
        .max_by_key(|entry| &entry.timestamp)
        .unwrap();
    assert_eq!(last.id, "s02");
    assert_eq!(last.timestamp, "2026-01-01T09:00:31.000Z");
    let first_user = rows
        .entries
        .iter()
        .filter(|entry| entry.role == Some(Role::User))
        .min_by_key(|entry| &entry.timestamp)
        .unwrap();
    let first = rows
        .blocks
        .iter()
        .find(|block| block.id == first_user.id && block.kind == User);
    assert_eq!(
        first.map(|block| block.text.as_str()),
        Some("markersubagent harbor")
    );
}

#[test]
fn a_custom_title_beats_an_ai_title_written_after_it() {
    assert_eq!(
        name_of(&[
            r#"{"type":"custom-title","customTitle":"Mine","sessionId":"s"}"#,
            ENTRY,
            r#"{"type":"ai-title","aiTitle":"Generated","sessionId":"s"}"#,
        ])
        .as_deref(),
        Some("Mine")
    );
}

#[test]
fn the_ai_title_written_last_names_a_session_without_a_custom_title() {
    assert_eq!(
        name_of(&[
            r#"{"type":"ai-title","aiTitle":"Zulu","sessionId":"s"}"#,
            ENTRY,
            r#"{"type":"ai-title","aiTitle":"Alpha","sessionId":"s"}"#,
        ])
        .as_deref(),
        Some("Alpha")
    );
}

#[test]
fn an_empty_title_written_last_does_not_replace_an_earlier_one() {
    assert_eq!(
        name_of(&[
            r#"{"type":"custom-title","customTitle":"Kept","sessionId":"s"}"#,
            ENTRY,
            r#"{"type":"custom-title","customTitle":"","sessionId":"s"}"#,
        ])
        .as_deref(),
        Some("Kept")
    );
}

fn write_bytes(root: &Path, name: &str, bytes: &[u8]) {
    let directory = root.join("p");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join(name), bytes).unwrap();
}

#[test]
fn a_half_written_last_line_with_invalid_utf8_is_skipped() {
    let root = tempfile::tempdir().unwrap();
    let mut bytes = ENTRY.as_bytes().to_vec();
    bytes.extend_from_slice(
        b"\n{\"type\":\"user\",\"uuid\":\"x2\",\"message\":{\"content\":\"caf\xc3",
    );
    write_bytes(root.path(), "s.jsonl", &bytes);
    let rows = run(root.path());
    assert_eq!(
        rows.blocks()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>(),
        ["hello"]
    );
}

#[test]
fn valid_lines_of_a_file_with_invalid_utf8_keep_their_text_exactly() {
    let root = tempfile::tempdir().unwrap();
    let first = r#"{"type":"user","uuid":"x1","parentUuid":null,"timestamp":"2026-01-03T09:00:00.000Z","sessionId":"s","cwd":"/w","message":{"role":"user","content":"caf\u00e9 é 🦊 back\\x41 \"q\""}}"#;
    let last = r#"{"type":"user","uuid":"x3","parentUuid":"x1","timestamp":"2026-01-03T09:00:02.000Z","sessionId":"s","cwd":"/w","message":{"role":"user","content":"after"}}"#;
    let mut bytes = first.as_bytes().to_vec();
    bytes.extend_from_slice(b"\n{\"uuid\":\"x2\",\"message\":\"bad \xff\xfe bytes\"}\n");
    bytes.extend_from_slice(last.as_bytes());
    write_bytes(root.path(), "s.jsonl", &bytes);
    let rows = run(root.path());
    let texts: Vec<_> = rows.blocks().map(|block| block.text.as_str()).collect();
    assert_eq!(texts, ["café é 🦊 back\\x41 \"q\"", "after"]);
}

#[test]
fn line_order_survives_invalid_utf8_when_naming_a_session() {
    let root = tempfile::tempdir().unwrap();
    let lines = [
        br#"{"type":"custom-title","customTitle":"Zebra notes","sessionId":"s"}"#.as_slice(),
        ENTRY.as_bytes(),
        b"{\"uuid\":\"bad\xff\"}",
        br#"{"type":"custom-title","customTitle":"Final name","sessionId":"s"}"#,
    ];
    let mut bytes = Vec::new();
    for line in lines {
        bytes.extend_from_slice(line);
        bytes.push(b'\n');
    }
    write_bytes(root.path(), "s.jsonl", &bytes);
    let rows = run(root.path());
    assert_eq!(
        rows.sessions().next().unwrap().1.name.as_deref(),
        Some("Final name")
    );
}

fn trace(bytes: impl AsRef<[u8]>) -> (Vec<String>, rutter::harness::FileRead) {
    use rutter::harness::Row;
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    let mut rows = Vec::new();
    let result = Harness::ClaudeCode
        .read(file.path(), |row| match row {
            Row::Entry(entry) => rows.push(format!(
                "{} {:?} {:?} {}",
                entry.id, entry.parent_id, entry.kind, entry.timestamp
            )),
            Row::Block(block) => rows.push(format!(
                "{} {} {} {}: {}",
                block.entry_id, block.timestamp, block.ordinal, block.kind, block.text
            )),
        })
        .unwrap();
    (rows, result)
}

#[test]
fn blocks_stream_in_file_order_with_gap_free_ordinals_before_the_entries() {
    use serde_json::json;
    let rows = trace([
        message_line("z", None, "assistant", Some("m"), json!([{"type":"image"}, {"type":"text","text":"first"}, {"type":"text","text":""}]), 3),
        message_line("q", Some("z"), "system", None, json!(null), 2),
        message_line("part", Some("q"), "assistant", Some("m"), json!([{"type":"text","text":"second"}]), 1),
        message_line("a", Some("part"), "user", None, json!("last"), 4),
    ].join("\n")).0;
    assert_eq!(
        rows,
        [
            "z 2026-01-03T09:00:03.000Z 1 assistant: first",
            "z 2026-01-03T09:00:03.000Z 2 assistant: second",
            "a 2026-01-03T09:00:04.000Z 1 user: last",
            "z None Message(Assistant) 2026-01-03T09:00:03.000Z",
            "q Some(\"z\") Other 2026-01-03T09:00:02.000Z",
            "a Some(\"z\") Message(User) 2026-01-03T09:00:04.000Z",
        ]
    );
}

#[test]
fn tool_call_arguments_keep_normalized_json_in_source_order() {
    let line = r#"{"type":"assistant","uuid":"a","timestamp":"2026-01-03T09:00:00.000Z","cwd":"/w","message":{"content":[
        {"type":"tool_use","name":"Read","input":{ "z": [1.00e+03,-0,1e-6], "a\u0062":"\u00e9\/\u000b", "ab": "second" }},
        {"type":"tool_use","name":"Read","input":"\u00e9\/"},
        {"type":"tool_use","name":"Read","input":null},
        {"type":"tool_use","name":"Read"},
        {"type":"tool_use","input":{}},
        {"type":"tool_use","name":"","input":false}
    ]}}"#.replace('\n', "");
    let rows = trace(line).0;
    assert_eq!(
        rows,
        [
            r#"a 2026-01-03T09:00:00.000Z 1 tool_call: Read {"z":[1000.0,0,0.000001],"ab":"é/\u000B","ab":"second"}"#,
            r#"a 2026-01-03T09:00:00.000Z 2 tool_call: Read "é/""#,
            "a 2026-01-03T09:00:00.000Z 3 tool_call: Read",
            "a 2026-01-03T09:00:00.000Z 4 tool_call: Read",
            "a 2026-01-03T09:00:00.000Z 5 tool_call:  false",
            "a None Message(Assistant) 2026-01-03T09:00:00.000Z",
        ]
    );
}

#[test]
fn session_start_and_cwd_consider_every_line_not_only_entry_heads() {
    use rutter::harness::{FileRead, SessionRow};
    let lines = [
        r#"{"uuid":"head","type":"assistant","timestamp":"2026-01-01T00:00:03.000Z","cwd":"/head","message":{"id":"m"}}"#,
        r#"{"uuid":"part","type":"assistant","timestamp":"2026-01-01T00:00:01.000Z","cwd":"/part","message":{"id":"m"}}"#,
        r#"{"uuid":"tie","type":"system","timestamp":"2026-01-01T00:00:01.000Z","cwd":"/tie"}"#,
        r#"{"uuid":"no-cwd","type":"system","timestamp":"2026-01-01T00:00:00.000Z"}"#,
        r#"{"type":"custom-title","customTitle":"Title without an entry"}"#,
    ];
    assert_eq!(
        trace(lines.join("\n")).1,
        FileRead::Read {
            session: Some(SessionRow {
                started: "2026-01-01T00:00:00.000Z".into(),
                cwd: "/part".into(),
                name: Some("Title without an entry".into()),
            }),
        }
    );
}

#[test]
fn a_file_that_vanishes_before_reading_returns_missing() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let path = file.path().to_owned();
    file.close().unwrap();
    assert_eq!(
        Harness::ClaudeCode
            .read(&path, |_| panic!("unexpected row"))
            .unwrap(),
        FileRead::Missing,
    );
}

#[test]
fn unpaired_surrogates_in_ignored_fields_invalidate_the_whole_line() {
    let lines = [
        r#"{"uuid":"bad-high","timestamp":"2026-01-03T09:00:01.000Z","unknown":"\ud800"}"#,
        r#"{"uuid":"bad-low","timestamp":"2026-01-03T09:00:01.000Z","unknown":"\udc00"}"#,
        r#"{"uuid":"ready","timestamp":"2026-01-03T09:00:01.000Z","type":"user","unknown":"\\ud800","message":{"content":"\ud83d\ude00"}}"#,
    ];
    assert_eq!(
        trace(lines.join("\n")).0,
        [
            "ready 2026-01-03T09:00:01.000Z 1 user: 😀",
            "ready None Message(User) 2026-01-03T09:00:01.000Z",
        ]
    );
}

#[test]
fn an_unreadable_file_reports_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let error = Harness::ClaudeCode
        .read(dir.path(), |_| panic!("unexpected row"))
        .unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with(&format!("cannot read {}: ", dir.path().display()))
    );
}

#[test]
fn complete_last_line_needs_no_newline_and_partial_last_line_is_skipped() {
    let expected = trace(ENTRY).0;
    assert_eq!(expected.len(), 2);
    let partial = r#"{"type":"user","uuid":"partial","timestamp":"2026-01-03T09:00:01.000Z""#;
    assert_eq!(trace(format!("{ENTRY}\n{partial}")).0, expected);
}

#[test]
fn missing_or_null_identity_fields_skip_rows_but_empty_strings_do_not() {
    let lines = [
        r#"{"timestamp":"2026-01-03T09:00:00.000Z","cwd":"/missing-id"}"#,
        r#"{"uuid":null,"timestamp":"2026-01-03T09:00:00.000Z","cwd":"/null-id"}"#,
        r#"{"uuid":"missing-time","cwd":"/missing-time"}"#,
        r#"{"uuid":"null-time","timestamp":null,"cwd":"/null-time"}"#,
    ];
    assert_eq!(
        trace(lines.join("\n")),
        (vec![], FileRead::Read { session: None })
    );
    let empty =
        r#"{"uuid":"","timestamp":"","cwd":"","type":"user","message":{"content":"hello"}}"#;
    let (rows, result) = trace(empty);
    assert_eq!(rows, ["  1 user: hello", " None Message(User) "]);
    assert_eq!(
        result,
        FileRead::Read {
            session: Some(SessionRow {
                started: "".into(),
                cwd: "".into(),
                name: None
            }),
        }
    );
}

#[test]
fn mixed_result_content_suppresses_the_user_role_but_keeps_text_and_results() {
    let rows = trace(r#"{"uuid":"x","timestamp":"2026-01-03T09:00:00.000Z","type":"user","message":{"content":[
        null,
        {"type":"text","text":{"z":1.0e-6,"a":"\u00e9\/"}},
        {"type":"tool_result","content":[1,{"type":"image","text":"ignored"},{"type":"text","text":null},{"type":"text","text":true},{"type":"text","text":""}]},
        {"type":"text","text":"last"}
    ]}}"#.replace('\n', "")).0;
    assert_eq!(
        rows,
        [
            r#"x 2026-01-03T09:00:00.000Z 1 user: {"z":0.000001,"a":"é/"}"#,
            "x 2026-01-03T09:00:00.000Z 2 tool_result: true",
            "x 2026-01-03T09:00:00.000Z 3 user: last",
            "x None Other 2026-01-03T09:00:00.000Z",
        ]
    );
}

#[test]
fn invalid_utf8_in_an_otherwise_complete_line_invalidates_the_entry() {
    let mut bytes = format!("{ENTRY}\n").into_bytes();
    bytes.extend_from_slice(b"{\"uuid\":\"bad\",\"timestamp\":\"2026-01-03T09:00:01.000Z\",\"type\":\"user\",\"message\":{\"content\":\"\xff\"}}\n");
    bytes.extend_from_slice(
        br#"{"uuid":"after","timestamp":"2026-01-03T09:00:02.000Z","type":"system"}"#,
    );
    assert_eq!(
        trace(bytes).0,
        [
            "x1 2026-01-03T09:00:00.000Z 1 user: hello",
            "x1 None Message(User) 2026-01-03T09:00:00.000Z",
            "after None Other 2026-01-03T09:00:02.000Z",
        ]
    );
}

#[test]
fn invalid_json_and_trailing_commas_do_not_hide_surrounding_entries() {
    let valid = r#"{"uuid":"after","timestamp":"2026-01-03T09:00:01.000Z","type":"system"}"#;
    let lines = [
        ENTRY,
        r#"{"uuid":"invalid","timestamp":"2026-01-03T09:00:01.000Z","data":[broken]}"#,
        r#"{"uuid":"comma","timestamp":"2026-01-03T09:00:01.000Z",}"#,
        r#"{"uuid":"nested-comma","timestamp":"2026-01-03T09:00:01.000Z","message":{"content":[{"type":"text","text":"ignored"},]}}"#,
        valid,
    ];
    assert_eq!(
        trace(lines.join("\n")).0,
        [
            "x1 2026-01-03T09:00:00.000Z 1 user: hello",
            "x1 None Message(User) 2026-01-03T09:00:00.000Z",
            "after None Other 2026-01-03T09:00:01.000Z",
        ]
    );
}
