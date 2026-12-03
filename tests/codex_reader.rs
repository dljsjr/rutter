use rutter::block::Kind;
use rutter::harness::{EntryKind, FileRead, Harness, Role, Row, SessionRow};

const META: &str = r#"{"timestamp":"2026-12-03T00:14:36.042Z","ordinal":0,"type":"session_meta","payload":{"session_id":"01a00000-0000-7000-8000-000000000001","id":"01a00000-0000-7000-8000-000000000001","timestamp":"2026-12-03T00:14:35.773Z","cwd":"/work/harbor","originator":"codex_exec","cli_version":"0.172.0","base_instructions":{"text":"Base instructions."},"history_mode":"paginated"}}"#;

fn rollout(lines: &[&str]) -> tempfile::NamedTempFile {
    let file = tempfile::Builder::new()
        .prefix("rollout-")
        .suffix(".jsonl")
        .tempfile()
        .unwrap();
    std::fs::write(file.path(), lines.join("\n") + "\n").unwrap();
    file
}

#[test]
fn the_session_row_has_the_start_and_working_directory_of_session_meta_and_no_name() {
    let file = rollout(&[META]);
    let read = Harness::Codex
        .read(file.path(), |row| panic!("unexpected row {row:?}"))
        .unwrap();
    assert_eq!(
        read,
        FileRead::Read {
            session: Some(SessionRow {
                started: "2026-12-03T00:14:35.773Z".into(),
                cwd: "/work/harbor".into(),
                name: None,
            })
        }
    );
}

#[derive(Debug, PartialEq)]
enum Read {
    Entry {
        id: String,
        parent: Option<String>,
        timestamp: String,
        kind: String,
    },
    Block {
        entry: String,
        ordinal: u32,
        kind: Kind,
        text: String,
    },
}

fn rows(lines: &[&str]) -> Vec<Read> {
    rows_of(rollout(lines).path())
}

fn rows_of(path: &std::path::Path) -> Vec<Read> {
    let mut rows = Vec::new();
    Harness::Codex
        .read(path, |row| {
            rows.push(match row {
                Row::Entry(entry) => Read::Entry {
                    id: entry.id.into(),
                    parent: entry.parent_id.map(Into::into),
                    timestamp: entry.timestamp.into(),
                    kind: format!("{:?}", entry.kind),
                },
                Row::Block(block) => {
                    assert!(block.tool.is_none());
                    Read::Block {
                        entry: block.entry_id.into(),
                        ordinal: block.ordinal,
                        kind: block.kind,
                        text: block.text.into(),
                    }
                }
            })
        })
        .unwrap();
    rows
}

fn entry(id: &str, parent: Option<&str>, timestamp: &str, kind: EntryKind<'_>) -> Read {
    Read::Entry {
        id: id.into(),
        parent: parent.map(Into::into),
        timestamp: timestamp.into(),
        kind: format!("{kind:?}"),
    }
}

fn block(entry: &str, ordinal: u32, kind: Kind, text: &str) -> Read {
    Read::Block {
        entry: entry.into(),
        ordinal,
        kind,
        text: text.into(),
    }
}

const CONTEXT: &str = r##"{"timestamp":"2026-12-03T00:14:37.103Z","ordinal":7,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000007","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /work/harbor\n\nAgents notes."},{"type":"input_text","text":"<environment_context>\n  <cwd>/work/harbor</cwd>\n</environment_context>"}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256877.103,"content_item_kinds":["agents_md.instructions","environments.environment_context"],"content_item_metadata":[{"provenance":{"type":"agents_md"}},{"provenance":{"type":"harness","hook":false}}]}},"metadata":{"history_sequence":6,"sampled_through_sequence":0,"client_authored":false,"model_search_state":"unused"}}"##;

const USER: &str = r#"{"timestamp":"2026-12-03T00:14:37.211Z","ordinal":11,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000011","role":"user","content":[{"type":"input_text","text":"Plan the harbor garden."}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256877.211,"content_item_kinds":["user.text"],"content_item_metadata":[{"provenance":{"type":"user"}}]}},"metadata":{"history_sequence":7,"sampled_through_sequence":0,"client_authored":false,"user_input_order":0,"model_search_state":"unused"}}"#;

#[test]
fn typed_parts_of_a_user_message_are_user_blocks_of_an_entry_named_by_the_ordinal() {
    assert_eq!(
        rows(&[META, CONTEXT, USER]),
        [
            entry(
                "11",
                None,
                "2026-12-03T00:14:37.211Z",
                EntryKind::Message(Role::User)
            ),
            block("11", 1, Kind::User, "Plan the harbor garden."),
        ]
    );
}

const EMPTY_ASSISTANT: &str = r#"{"timestamp":"2026-12-03T00:14:38.020Z","ordinal":14,"type":"response_item","payload":{"type":"message","status":"completed","id":"msg_0a00000000000000000000000000000000000000000000000014","role":"assistant","content":[{"type":"output_text","text":"","annotations":[],"logprobs":[]}],"phase":"commentary","internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256878.02,"content_item_kinds":["unknown"]}},"metadata":{"history_sequence":8,"sampled_through_sequence":7,"client_authored":false,"model_search_state":"unused"}}"#;

const ASSISTANT: &str = r#"{"timestamp":"2026-12-03T00:14:39.516Z","ordinal":16,"type":"response_item","payload":{"type":"message","status":"completed","id":"msg_0a00000000000000000000000000000000000000000000000016","role":"assistant","content":[{"type":"output_text","text":"Bright garden lantern.","annotations":[],"logprobs":[]},{"type":"refusal","refusal":"Harbor refusal."},{"type":"output_text","text":"Quiet harbor wall.","annotations":[],"logprobs":[]}],"phase":"final_answer","internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256879.386,"content_item_kinds":["unknown"]}},"metadata":{"history_sequence":9,"sampled_through_sequence":8,"client_authored":false,"user_input_order":1,"model_search_state":"unused"}}"#;

#[test]
fn output_text_of_an_assistant_message_is_an_assistant_block_and_empty_text_gives_no_entry() {
    assert_eq!(
        rows(&[META, USER, EMPTY_ASSISTANT, ASSISTANT]),
        [
            entry(
                "11",
                None,
                "2026-12-03T00:14:37.211Z",
                EntryKind::Message(Role::User)
            ),
            block("11", 1, Kind::User, "Plan the harbor garden."),
            entry(
                "16",
                Some("11"),
                "2026-12-03T00:14:39.516Z",
                EntryKind::Message(Role::Assistant)
            ),
            block("16", 1, Kind::Assistant, "Bright garden lantern."),
            block("16", 2, Kind::Assistant, "Quiet harbor wall."),
        ]
    );
}

#[test]
fn only_parts_that_codex_marks_as_typed_by_the_user_and_hold_text_are_user_blocks() {
    let mixed = r#"{"timestamp":"2026-12-03T00:14:40.100Z","ordinal":20,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000020","role":"user","content":[{"type":"input_text","text":""},{"type":"input_text","text":"Harbor note from a hook."},{"type":"input_image","image_url":"data:image/png;base64,AAAA"},{"type":"input_text","text":"Second garden line."}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a2","create_time":1796256880.1,"content_item_kinds":["user.text","hooks.additional_context","user.image","user.text"]}}}"#;
    let unmarked = r#"{"timestamp":"2026-12-03T00:14:40.200Z","ordinal":21,"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Unmarked harbor text."}]}}"#;
    assert_eq!(
        rows(&[META, mixed, unmarked]),
        [
            entry(
                "20",
                None,
                "2026-12-03T00:14:40.100Z",
                EntryKind::Message(Role::User)
            ),
            block("20", 1, Kind::User, "Second garden line."),
        ]
    );
}

#[test]
fn a_part_that_holds_no_text_keeps_the_kinds_of_the_later_parts_in_place() {
    let line = r#"{"timestamp":"2026-12-03T00:14:41.000Z","ordinal":22,"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_file","text":{"name":"harbor.txt"}},{"type":"input_text","text":"Harbor context."},{"type":"input_text","text":"Typed garden."}],"internal_chat_message_metadata_passthrough":{"content_item_kinds":["user.file","environments.environment_context","user.text"]}}}"#;
    assert_eq!(
        rows(&[META, line]),
        [
            entry(
                "22",
                None,
                "2026-12-03T00:14:41.000Z",
                EntryKind::Message(Role::User)
            ),
            block("22", 1, Kind::User, "Typed garden."),
        ]
    );
}

#[test]
fn a_file_without_ordinals_gives_the_session_row_and_no_entries_yet() {
    let lines = [
        r#"{"timestamp":"2026-12-03T00:29:12.091Z","type":"session_meta","payload":{"id":"01a00000-0000-7000-8000-000000000006","timestamp":"2026-12-03T00:29:11.893Z","cwd":"/work/garden","originator":"codex_exec","cli_version":"0.140.0","source":"exec","thread_source":"user","model_provider":"openai","base_instructions":{"text":"Base instructions."},"git":{}}}"#,
        r#"{"timestamp":"2026-12-03T00:29:13.112Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Legacy harbor question."}]}}"#,
        r#"{"timestamp":"2026-12-03T00:29:24.569Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Legacy garden answer."}],"phase":"final_answer"}}"#,
    ];
    let file = rollout(&lines);
    let read = Harness::Codex
        .read(file.path(), |row| panic!("unexpected row {row:?}"))
        .unwrap();
    assert_eq!(
        read,
        FileRead::Read {
            session: Some(SessionRow {
                started: "2026-12-03T00:29:11.893Z".into(),
                cwd: "/work/garden".into(),
                name: None,
            })
        }
    );
}

#[test]
fn a_compressed_rollout_gives_the_same_rows_as_its_plain_copy() {
    let lines = [META, USER, ASSISTANT];
    let plain = rows(&lines);
    let directory = tempfile::tempdir().unwrap();
    let path = directory
        .path()
        .join("rollout-2026-12-02T18-14-35-01a00000-0000-7000-8000-000000000001.jsonl.zst");
    let text = lines.join("\n") + "\n";
    std::fs::write(
        &path,
        ruzstd::encoding::compress_to_vec(
            text.as_bytes(),
            ruzstd::encoding::CompressionLevel::Fastest,
        ),
    )
    .unwrap();
    assert_eq!(rows_of(&path), plain);
    assert_eq!(plain.len(), 5);
}
