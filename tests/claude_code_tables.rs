use rutter::duckdb::{FilePlan, query};
use rutter::harness::Harness;
use rutter::scope::{Location, Source, list};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const FIRST: &str = "11111111-0000-4000-8000-000000000001";
const SECOND: &str = "22222222-0000-4000-8000-000000000002";

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/claude-code/projects")
}

fn run<T: serde::de::DeserializeOwned>(root: &Path, select: &str) -> Vec<T> {
    let files = list(&Source {
        harness: Harness::ClaudeCode,
        location: Location::Root(root.to_path_buf()),
    })
    .unwrap()
    .into_iter()
    .filter(|file| file.parent.is_none())
    .collect::<Vec<_>>();
    let plan = FilePlan::new(&files).unwrap();
    let tables = Harness::ClaudeCode.tables(&plan.sql());
    query(&format!("WITH {tables} {select}")).unwrap()
}

fn fixtures<T: serde::de::DeserializeOwned>(select: &str) -> Vec<T> {
    run(&fixture_root(), select)
}

#[derive(Debug, Deserialize, PartialEq)]
struct Text {
    text: String,
}

fn texts(kind: &str, id: &str) -> Vec<String> {
    let rows: Vec<Text> = fixtures(&format!(
        "SELECT text FROM blocks WHERE kind = '{kind}' AND id = '{id}' ORDER BY ordinal"
    ));
    rows.into_iter().map(|row| row.text).collect()
}

#[test]
fn user_entry_with_string_content_gives_one_user_block() {
    let file = fixture_root()
        .join("-Users-me-proj-a")
        .join(format!("{FIRST}.jsonl"));
    let mut user = Vec::new();
    Harness::ClaudeCode
        .read(&file, |row| {
            if let rutter::harness::Row::Block(block) = row
                && block.entry_id == "a01"
                && block.kind == rutter::block::Kind::User
            {
                user.push(block.text.to_owned());
            }
        })
        .unwrap();
    assert_eq!(user, ["Plan the harbor garden."]);
}

#[test]
fn user_entry_with_text_list_gives_one_block_per_text_in_order_and_skips_images() {
    let file = fixture_root()
        .join("-Users-me-proj-a")
        .join(format!("{FIRST}.jsonl"));
    let mut user = Vec::new();
    Harness::ClaudeCode
        .read(&file, |row| {
            if let rutter::harness::Row::Block(block) = row
                && block.entry_id == "a11"
                && block.kind == rutter::block::Kind::User
            {
                user.push(block.text.to_owned());
            }
        })
        .unwrap();
    assert_eq!(user, ["Garden list first.", "Garden list second."]);
}

#[test]
fn assistant_text_element_gives_an_assistant_block() {
    assert_eq!(texts("assistant", "a02"), ["Bright garden lantern."]);
}

#[test]
fn thinking_element_gives_a_thinking_block() {
    assert_eq!(texts("thinking", "a03"), ["Consider harbor routes."]);
}

#[derive(Debug, Deserialize, PartialEq)]
struct Count {
    n: i64,
}

fn block_count(id: &str) -> i64 {
    let rows: Vec<Count> = fixtures(&format!(
        "SELECT count(*) AS n FROM blocks WHERE id = '{id}'"
    ));
    rows[0].n
}

#[test]
fn empty_thinking_gives_no_block() {
    let rows: Vec<Count> =
        fixtures("SELECT count(*) AS n FROM blocks WHERE id = 'a03' AND kind = 'thinking'");
    assert_eq!(rows[0].n, 1);
}

#[test]
fn tool_use_element_gives_a_tool_call_block_of_name_and_input() {
    assert_eq!(
        texts("tool_call", "a03"),
        [
            r#"Read {"path":"harbor map"}"#,
            r#"Grep {"pattern":"garden"}"#
        ]
    );
}

#[derive(Debug, Deserialize, PartialEq)]
struct KindText {
    kind: String,
    text: String,
}

#[test]
fn blocks_of_one_entry_are_ordered_by_ordinal_in_content_order() {
    let rows: Vec<KindText> =
        fixtures("SELECT kind, text FROM blocks WHERE id = 'a09' ORDER BY ordinal");
    let pairs: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.kind.as_str(), row.text.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("thinking", "Quiet harbor thought."),
            ("assistant", "Garden answer."),
            ("tool_call", r#"Bash {"command":"ls"}"#),
        ]
    );
}

#[test]
fn tool_results_of_string_and_list_content_give_one_block_per_text_in_order() {
    let file = fixture_root()
        .join("-Users-me-proj-a")
        .join(format!("{FIRST}.jsonl"));
    let mut results = Vec::new();
    Harness::ClaudeCode
        .read(&file, |row| {
            if let rutter::harness::Row::Block(block) = row
                && block.entry_id == "a07"
                && block.kind == rutter::block::Kind::ToolResult
            {
                results.push(block.text.to_owned());
            }
        })
        .unwrap();
    assert_eq!(
        results,
        [
            "Harbor map result.",
            "Garden grep result.",
            "Second garden line."
        ]
    );
}

#[test]
fn meta_user_string_gives_a_custom_message_and_no_user_block() {
    let file = fixture_root()
        .join("-Users-me-proj-a")
        .join(format!("{FIRST}.jsonl"));
    let mut blocks = Vec::new();
    Harness::ClaudeCode
        .read(&file, |row| {
            if let rutter::harness::Row::Block(block) = row
                && block.entry_id == "a10"
            {
                blocks.push((block.kind, block.text.to_owned()));
            }
        })
        .unwrap();
    assert_eq!(
        blocks,
        [(
            rutter::block::Kind::CustomMessage,
            "Harbor meta note.".into()
        )]
    );
}

#[test]
fn meta_user_list_gives_a_custom_message_per_text() {
    assert_eq!(texts("custom_message", "b03"), ["Garden meta list."]);
}

#[test]
fn compact_summary_gives_no_block() {
    assert_eq!(block_count("a18"), 0);
}

#[test]
fn queued_command_in_prompt_mode_gives_a_user_block() {
    assert_eq!(texts("user", "a12"), ["Queued harbor question."]);
}

#[test]
fn queued_command_in_other_mode_or_with_own_meta_gives_a_custom_message() {
    assert_eq!(texts("custom_message", "a13"), ["markerqueuedother"]);
    assert_eq!(texts("custom_message", "a14"), ["markerqueuedmeta"]);
    assert!(texts("user", "a13").is_empty());
    assert!(texts("user", "a14").is_empty());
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
    let rows: Vec<Count> = fixtures(
        "SELECT count(*) AS n FROM blocks WHERE regexp_matches(text, \
         'markersystem|markerattachment|markersummary|markerblob|markersubagent|markerqueuedlist')",
    );
    assert_eq!(rows[0].n, 0);
}

#[test]
fn incomplete_last_line_is_ignored() {
    let rows: Vec<Count> = fixtures(&format!(
        "SELECT count(*) AS n FROM blocks WHERE filename LIKE '%{FIRST}.jsonl' AND id = 'a21'"
    ));
    assert_eq!(rows[0].n, 0);
}

#[derive(Debug, Deserialize, PartialEq)]
struct Id {
    id: String,
}

fn ids(select: &str) -> Vec<String> {
    let rows: Vec<Id> = fixtures(select);
    rows.into_iter().map(|row| row.id).collect()
}

#[test]
fn reply_lines_with_one_message_id_are_one_entry() {
    let all = ids(&format!(
        "SELECT id FROM entries WHERE filename LIKE '%{FIRST}.jsonl' ORDER BY timestamp"
    ));
    let expected: Vec<String> = (1..=20)
        .filter(|n| ![4, 5, 6, 8].contains(n))
        .map(|n| format!("a{n:02}"))
        .collect();
    assert_eq!(all, expected);
}

#[derive(Debug, Deserialize, PartialEq)]
struct Parent {
    id: String,
    parent_id: Option<String>,
}

fn parent_of(id: &str) -> Option<String> {
    let rows: Vec<Parent> = fixtures(&format!(
        "SELECT id, parent_id FROM entries WHERE id = '{id}'"
    ));
    assert_eq!(rows.len(), 1);
    rows.into_iter().next().and_then(|row| row.parent_id)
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
    let children = ids("SELECT id FROM entries WHERE parent_id = 'a03' ORDER BY id");
    assert_eq!(children, ["a07"]);
    assert_eq!(parent_of("a09").as_deref(), Some("a07"));
}

#[derive(Debug, Deserialize, PartialEq)]
struct Role {
    role: Option<String>,
}

fn role_of(id: &str) -> Option<String> {
    let rows: Vec<Role> = fixtures(&format!("SELECT role FROM entries WHERE id = '{id}'"));
    assert_eq!(rows.len(), 1);
    rows.into_iter().next().and_then(|row| row.role)
}

#[test]
fn assistant_entries_have_the_assistant_role() {
    assert_eq!(role_of("a02").as_deref(), Some("assistant"));
    assert_eq!(role_of("a09").as_deref(), Some("assistant"));
}

#[test]
fn user_entries_with_text_have_the_user_role() {
    assert_eq!(role_of("a01").as_deref(), Some("user"));
    assert_eq!(role_of("a11").as_deref(), Some("user"));
    assert_eq!(role_of("b07").as_deref(), Some("user"));
}

#[test]
fn queued_command_the_user_wrote_has_the_user_role() {
    assert_eq!(role_of("a12").as_deref(), Some("user"));
}

#[test]
fn entries_the_session_does_not_count_have_a_null_role() {
    for id in [
        "a07", "a10", "b03", "a13", "a14", "a15", "a16", "a17", "a18", "b06", "b09",
    ] {
        assert_eq!(role_of(id), None, "{id}");
    }
}

#[derive(Debug, Deserialize, PartialEq)]
struct Started {
    filename: String,
    started: String,
}

#[test]
fn sessions_started_is_the_earliest_entry_timestamp() {
    let rows: Vec<Started> = fixtures("SELECT filename, started FROM sessions ORDER BY filename");
    assert_eq!(rows.len(), 2);
    assert!(rows[0].filename.ends_with(&format!("{FIRST}.jsonl")));
    assert_eq!(rows[0].started, "2026-01-01T09:00:01.000Z");
    assert!(rows[1].filename.ends_with(&format!("{SECOND}.jsonl")));
    assert_eq!(rows[1].started, "2026-01-02T09:00:01.000Z");
}

#[derive(Debug, Deserialize, PartialEq)]
struct Cwd {
    cwd: String,
}

#[test]
fn sessions_cwd_is_that_of_the_earliest_entry_even_when_the_directory_changes_later() {
    let rows: Vec<Cwd> = fixtures("SELECT cwd FROM sessions ORDER BY filename");
    let cwds: Vec<&str> = rows.iter().map(|row| row.cwd.as_str()).collect();
    assert_eq!(cwds, ["/Users/me/proj-a", "/Users/me/proj-b"]);
}

#[derive(Debug, Deserialize, PartialEq)]
struct Name {
    name: Option<String>,
}

#[test]
fn sessions_name_is_the_custom_title_before_the_ai_title() {
    let rows: Vec<Name> = fixtures("SELECT name FROM sessions ORDER BY filename");
    assert_eq!(rows[0].name.as_deref(), Some("Harbor planning"));
}

#[test]
fn sessions_name_is_the_ai_title_when_there_is_no_custom_title() {
    let rows: Vec<Name> = fixtures("SELECT name FROM sessions ORDER BY filename");
    assert_eq!(rows[1].name.as_deref(), Some("Garden survey"));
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
    let rows: Vec<Started> = run(root.path(), "SELECT filename, started FROM sessions");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].filename.ends_with("full.jsonl"));
}

fn name_of(lines: &[&str]) -> Option<String> {
    let root = tempfile::tempdir().unwrap();
    write_session(root.path(), "p", "s.jsonl", lines);
    let rows: Vec<Name> = run(root.path(), "SELECT name FROM sessions");
    assert_eq!(rows.len(), 1);
    rows.into_iter().next().and_then(|row| row.name)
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
    let rows: Vec<Text> = run(root.path(), "SELECT text FROM blocks");
    assert_eq!(
        rows,
        [Text {
            text: "hello".into()
        }]
    );
}

#[derive(Debug, Deserialize, PartialEq)]
struct Block {
    filename: String,
    id: String,
    timestamp: String,
    kind: String,
    text: String,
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
    let blocks: Vec<Block> = fixtures(
        "SELECT filename, id, timestamp, kind, text FROM blocks ORDER BY filename, timestamp, ordinal",
    );
    let actual: Vec<[String; 5]> = blocks
        .into_iter()
        .map(|block| {
            let stem = block
                .filename
                .rsplit('/')
                .next()
                .and_then(|name| name.strip_suffix(".jsonl"))
                .unwrap_or_default()
                .to_owned();
            [stem, block.id, block.timestamp, block.kind, block.text]
        })
        .collect();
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
    let rows: Vec<Block> = run(
        root.path(),
        "SELECT filename, id, timestamp, kind, text FROM blocks ORDER BY id, ordinal",
    );
    let actual: Vec<(&str, &str, &str)> = rows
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
    let parents: Vec<Parent> = run(root.path(), "SELECT id, parent_id FROM entries ORDER BY id");
    assert_eq!(
        parents,
        [
            Parent {
                id: "head".into(),
                parent_id: None
            },
            Parent {
                id: "result1".into(),
                parent_id: Some("head".into())
            }
        ]
    );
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
    let rows: Vec<Text> = run(
        root.path(),
        "SELECT text FROM blocks WHERE id = 'second' ORDER BY ordinal",
    );
    assert_eq!(
        rows.into_iter().map(|b| b.text).collect::<Vec<_>>(),
        ["second first", "second next", "first last"]
    );
    let parents: Vec<Parent> = run(
        root.path(),
        "SELECT id, parent_id FROM entries WHERE id = 'second'",
    );
    assert_eq!(
        parents,
        [Parent {
            id: "second".into(),
            parent_id: Some("reply".into())
        }]
    );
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
    let rows: Vec<Parent> = run(root.path(), "SELECT id, parent_id FROM entries ORDER BY id");
    assert_eq!(
        rows,
        [
            Parent {
                id: "a".into(),
                parent_id: None
            },
            Parent {
                id: "b".into(),
                parent_id: Some("a".into())
            },
            Parent {
                id: "r".into(),
                parent_id: Some("b".into())
            },
            Parent {
                id: "s".into(),
                parent_id: Some("r".into())
            },
        ]
    );
    let rows: Vec<Role> = run(
        root.path(),
        "SELECT role FROM entries WHERE id IN ('a', 'b')",
    );
    assert!(rows.iter().all(|r| r.role.as_deref() == Some("assistant")));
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
    let rows: Vec<Parent> = run(
        root.path(),
        "SELECT id, parent_id FROM entries ORDER BY timestamp",
    );
    assert_eq!(
        rows,
        [
            Parent {
                id: "reply".into(),
                parent_id: None
            },
            Parent {
                id: "result".into(),
                parent_id: Some("reply".into())
            },
            Parent {
                id: "note".into(),
                parent_id: Some("result".into())
            },
            Parent {
                id: "next".into(),
                parent_id: Some("note".into())
            },
        ]
    );
    let rows: Vec<KindText> = run(
        root.path(),
        "SELECT kind, text FROM blocks WHERE id = 'note'",
    );
    assert_eq!(
        rows,
        [KindText {
            kind: "custom_message".into(),
            text: "notice".into()
        }]
    );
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
    let rows: Vec<Id> = run(
        root.path(),
        "SELECT id FROM entries WHERE parent_id = 'reply' ORDER BY id",
    );
    assert_eq!(
        rows.into_iter().map(|r| r.id).collect::<Vec<_>>(),
        ["left", "right"]
    );
}

#[test]
fn no_entry_is_its_own_parent() {
    let rows: Vec<Count> = fixtures("SELECT count(*) AS n FROM entries WHERE id = parent_id");
    assert_eq!(rows[0].n, 0);
}

#[test]
fn entry_ids_are_unique_within_each_file() {
    let rows: Vec<Count> = fixtures(
        "SELECT count(*) AS n FROM (SELECT filename, id FROM entries GROUP BY filename, id HAVING count(*) > 1)",
    );
    assert_eq!(rows[0].n, 0);
}

#[test]
fn every_nonnull_parent_is_an_entry_in_the_same_file() {
    let rows: Vec<Count> = fixtures(
        "SELECT count(*) AS n FROM entries e LEFT JOIN entries p ON p.filename = e.filename AND p.id = e.parent_id WHERE e.parent_id IS NOT NULL AND p.id IS NULL",
    );
    assert_eq!(rows[0].n, 0);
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
    let rows: Vec<Parent> = run(root.path(), "SELECT id, parent_id FROM entries");
    assert_eq!(
        rows,
        [Parent {
            id: "orphan".into(),
            parent_id: None
        }]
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
    let rows: Vec<Id> = run(root.path(), "SELECT id FROM entries ORDER BY id");
    assert_eq!(
        rows.into_iter().map(|r| r.id).collect::<Vec<_>>(),
        ["matched", "reply", "unknown-first"]
    );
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
    let rows: Vec<Parent> = run(
        root.path(),
        "SELECT id, parent_id FROM entries WHERE id = 'result' ORDER BY filename",
    );
    assert_eq!(
        rows,
        [
            Parent {
                id: "result".into(),
                parent_id: Some("one".into())
            },
            Parent {
                id: "result".into(),
                parent_id: Some("two".into())
            },
        ]
    );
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
    let select = "SELECT kind, text FROM blocks ORDER BY kind, text";
    let grouped: Vec<KindText> = fixtures(select);
    let separate: Vec<KindText> = run(root.path(), select);
    assert_eq!(grouped, separate);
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
    let rows: Vec<Text> = run(root.path(), "SELECT text FROM blocks");
    assert_eq!(
        rows,
        [Text {
            text: "kept".into()
        }]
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
    let rows: Vec<Text> = run(root.path(), "SELECT text FROM blocks");
    assert!(rows.is_empty());
    let roles: Vec<Role> = run(root.path(), "SELECT id, role FROM entries");
    assert_eq!(roles.len(), 1);
    assert_eq!(roles[0].role, None);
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
    let rows: Vec<Text> = run(
        root.path(),
        "SELECT text FROM blocks WHERE id = 'm1' ORDER BY ordinal",
    );
    let texts: Vec<_> = rows.into_iter().map(|row| row.text).collect();
    assert_eq!(texts, ["one", "two", "three"]);
}

const NESTED_ID: &str = "11111111-0000-4000-8000-000000000001/subagents/agent-a1b2c3";

fn all_files() -> Vec<rutter::scope::SessionFile> {
    rutter::scope::list_nested(&Source {
        harness: Harness::ClaudeCode,
        location: Location::Root(fixture_root()),
    })
    .unwrap()
}

fn nested_files() -> Vec<rutter::scope::SessionFile> {
    all_files()
        .into_iter()
        .filter(|file| file.session_id == NESTED_ID)
        .collect()
}

fn with_ids<T: serde::de::DeserializeOwned>(
    files: &[rutter::scope::SessionFile],
    select: &str,
) -> Vec<(String, T)> {
    let plan = FilePlan::new(files).unwrap();
    let tables = Harness::ClaudeCode.tables(&plan.sql());
    let rows: Vec<serde_json::Value> = query(&format!("WITH {tables} {select}")).unwrap();
    rows.into_iter()
        .map(|row| {
            let filename = row["filename"].as_str().unwrap();
            (
                plan.session_id(filename).unwrap(),
                serde_json::from_value(row).unwrap(),
            )
        })
        .collect()
}

fn nested<T: serde::de::DeserializeOwned>(select: &str) -> Vec<(String, T)> {
    let files = nested_files();
    assert_eq!(files.len(), 1);
    with_ids(&files, select)
}

#[derive(Debug, Deserialize, PartialEq)]
struct EntryRow {
    id: String,
    parent_id: Option<String>,
    timestamp: String,
    role: Option<String>,
}

#[test]
fn nested_file_gives_its_sidechain_entries_under_the_nested_id() {
    let rows: Vec<(String, EntryRow)> =
        nested("SELECT filename, id, parent_id, timestamp, role FROM entries ORDER BY id");
    let expected = [
        ("s01", None, "2026-01-01T09:00:30.000Z", "user"),
        ("s02", Some("s01"), "2026-01-01T09:00:31.000Z", "assistant"),
    ]
    .map(|(id, parent_id, timestamp, role)| EntryRow {
        id: id.into(),
        parent_id: parent_id.map(Into::into),
        timestamp: timestamp.into(),
        role: Some(role.into()),
    });
    assert!(rows.iter().all(|(session, _)| session == NESTED_ID));
    let rows: Vec<EntryRow> = rows.into_iter().map(|(_, row)| row).collect();
    assert_eq!(rows, expected);
}

#[derive(Debug, Deserialize, PartialEq)]
struct BlockRow {
    id: String,
    ordinal: i64,
    kind: String,
    text: String,
}

#[test]
fn nested_file_gives_its_marker_blocks_under_the_nested_id() {
    let rows: Vec<(String, BlockRow)> =
        nested("SELECT filename, id, ordinal, kind, text FROM blocks ORDER BY id");
    let expected = [
        ("s01", "user", "markersubagent harbor"),
        ("s02", "assistant", "markersubagent garden"),
    ]
    .map(|(id, kind, text)| BlockRow {
        id: id.into(),
        ordinal: 1,
        kind: kind.into(),
        text: text.into(),
    });
    assert!(rows.iter().all(|(session, _)| session == NESTED_ID));
    let rows: Vec<BlockRow> = rows.into_iter().map(|(_, row)| row).collect();
    assert_eq!(rows, expected);
}

#[derive(Debug, Deserialize, PartialEq)]
struct SessionRow {
    started: String,
    cwd: String,
    name: Option<String>,
}

#[test]
fn nested_sidechain_only_file_gives_a_sessions_row_with_its_first_entry_time_and_cwd() {
    let rows: Vec<(String, SessionRow)> =
        nested("SELECT filename, started, cwd, name FROM sessions");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, NESTED_ID);
    assert_eq!(
        rows[0].1,
        SessionRow {
            started: "2026-01-01T09:00:30.000Z".into(),
            cwd: "/Users/me/proj-a".into(),
            name: None,
        }
    );
}

#[test]
fn nested_file_is_a_session_apart_from_its_parent_although_both_carry_one_session_id() {
    let rows: Vec<(String, SessionRow)> = with_ids(
        &all_files(),
        "SELECT filename, started, cwd, name FROM sessions",
    );
    let mut ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, [FIRST, NESTED_ID, SECOND]);
}

#[test]
fn nested_file_summary_has_the_nested_id_counts_and_last_entry() {
    let summaries = rutter::summary::summaries(
        Harness::ClaudeCode,
        &nested_files(),
        &rutter::time::TimeRange::default(),
    )
    .unwrap();
    assert_eq!(summaries.len(), 1);
    let summary = &summaries[0];
    assert_eq!(summary.session_id, NESTED_ID);
    assert_eq!(summary.started, "2026-01-01T09:00:30.000Z");
    assert_eq!(summary.cwd, "/Users/me/proj-a");
    assert_eq!(summary.user_messages, 1);
    assert_eq!(summary.assistant_messages, 1);
    assert_eq!(summary.last_entry_id, "s02");
    assert_eq!(summary.last_activity, "2026-01-01T09:00:31.000Z");
    assert_eq!(
        summary.first_user_text.as_deref(),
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
    let rows: Vec<Text> = run(root.path(), "SELECT text FROM blocks");
    assert_eq!(
        rows,
        [Text {
            text: "hello".into()
        }]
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
    let rows: Vec<Text> = run(root.path(), "SELECT text FROM blocks ORDER BY id");
    let texts: Vec<&str> = rows.iter().map(|row| row.text.as_str()).collect();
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
    let rows: Vec<Name> = run(root.path(), "SELECT name FROM sessions");
    assert_eq!(rows[0].name.as_deref(), Some("Final name"));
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
                entry.id, entry.parent_id, entry.role, entry.timestamp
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
fn reply_rows_are_emitted_in_file_order_with_gap_free_ordinals() {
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
            "z None Some(Assistant) 2026-01-03T09:00:03.000Z",
            "z 2026-01-03T09:00:03.000Z 1 assistant: first",
            "q Some(\"z\") None 2026-01-03T09:00:02.000Z",
            "z 2026-01-03T09:00:03.000Z 2 assistant: second",
            "a Some(\"z\") Some(User) 2026-01-03T09:00:04.000Z",
            "a 2026-01-03T09:00:04.000Z 1 user: last",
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
            "a None Some(Assistant) 2026-01-03T09:00:00.000Z",
            r#"a 2026-01-03T09:00:00.000Z 1 tool_call: Read {"z":[1000.0,0,0.000001],"ab":"é/\u000B","ab":"second"}"#,
            r#"a 2026-01-03T09:00:00.000Z 2 tool_call: Read "é/""#,
            "a 2026-01-03T09:00:00.000Z 3 tool_call: Read",
            "a 2026-01-03T09:00:00.000Z 4 tool_call: Read",
            "a 2026-01-03T09:00:00.000Z 5 tool_call:  false",
        ]
    );
}
