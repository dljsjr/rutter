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
        rows(&[META, USER]),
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

#[test]
fn parts_that_codex_marks_as_context_are_custom_message_blocks_of_an_other_entry() {
    assert_eq!(
        rows(&[META, CONTEXT, USER]),
        [
            entry("7", None, "2026-12-03T00:14:37.103Z", EntryKind::Other),
            block(
                "7",
                1,
                Kind::CustomMessage,
                "# AGENTS.md instructions for /work/harbor\n\nAgents notes."
            ),
            block(
                "7",
                2,
                Kind::CustomMessage,
                "<environment_context>\n  <cwd>/work/harbor</cwd>\n</environment_context>"
            ),
            entry(
                "11",
                Some("7"),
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
fn parts_marked_as_typed_by_the_user_are_user_blocks_and_other_parts_with_text_custom_messages() {
    let mixed = r#"{"timestamp":"2026-12-03T00:14:40.100Z","ordinal":20,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000020","role":"user","content":[{"type":"input_text","text":""},{"type":"input_text","text":"Harbor note from a hook."},{"type":"input_image","image_url":"data:image/png;base64,AAAA"},{"type":"input_text","text":"Second garden line."}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a2","create_time":1796256880.1,"content_item_kinds":["user.text","hooks.additional_context","user.image","user.text"]}}}"#;
    assert_eq!(
        rows(&[META, mixed]),
        [
            entry(
                "20",
                None,
                "2026-12-03T00:14:40.100Z",
                EntryKind::Message(Role::User)
            ),
            block("20", 1, Kind::CustomMessage, "Harbor note from a hook."),
            block("20", 2, Kind::User, "Second garden line."),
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
            block("22", 1, Kind::CustomMessage, "Harbor context."),
            block("22", 2, Kind::User, "Typed garden."),
        ]
    );
}

const LEGACY_META: &str = r#"{"timestamp":"2026-12-03T00:29:12.091Z","type":"session_meta","payload":{"id":"01a00000-0000-7000-8000-000000000006","timestamp":"2026-12-03T00:29:11.893Z","cwd":"/work/garden","originator":"codex_exec","cli_version":"0.140.0","source":"exec","thread_source":"user","model_provider":"openai","base_instructions":{"text":"Base instructions."},"git":{}}}"#;

const LEGACY_TASK_STARTED: &str = r#"{"timestamp":"2026-12-03T00:29:12.093Z","type":"event_msg","payload":{"type":"task_started","turn_id":"01a00000-0000-7000-8000-0000000000b1","started_at":1796257752,"model_context_window":258400,"collaboration_mode_kind":"default"}}"#;

const LEGACY_USER: &str = r#"{"timestamp":"2026-12-03T00:29:13.112Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Legacy harbor question."}]}}"#;

const LEGACY_ASSISTANT: &str = r#"{"timestamp":"2026-12-03T00:29:24.569Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Legacy garden answer."}],"phase":"final_answer"}}"#;

#[test]
fn a_file_without_ordinals_names_each_entry_by_its_line_number_from_one() {
    let file = rollout(&[
        LEGACY_META,
        LEGACY_TASK_STARTED,
        LEGACY_USER,
        LEGACY_ASSISTANT,
    ]);
    let read = Harness::Codex.read(file.path(), |_| {}).unwrap();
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
    assert_eq!(
        rows_of(file.path()),
        [
            entry(
                "3",
                None,
                "2026-12-03T00:29:13.112Z",
                EntryKind::Message(Role::User)
            ),
            block("3", 1, Kind::User, "Legacy harbor question."),
            entry(
                "4",
                Some("3"),
                "2026-12-03T00:29:24.569Z",
                EntryKind::Message(Role::Assistant)
            ),
            block("4", 1, Kind::Assistant, "Legacy garden answer."),
        ]
    );
}

const DEVELOPER: &str = r#"{"timestamp":"2026-12-03T00:14:37.101Z","ordinal":3,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000003","role":"developer","content":[{"type":"input_text","text":"Base instructions."},{"type":"input_text","text":"Permissions placeholder."}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256877.101,"content_item_kinds":["model.base_instructions","permissions.instructions"],"content_item_metadata":[{"provenance":{"type":"harness","hook":false}},{"provenance":{"type":"harness","hook":false}}]}},"metadata":{"history_sequence":2,"sampled_through_sequence":0,"client_authored":false,"model_search_state":"unused"}}"#;

const HOOK: &str = r#"{"timestamp":"2026-12-03T00:14:37.213Z","ordinal":13,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000013","role":"developer","content":[{"type":"input_text","text":"Harbor hook context."}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256877.213,"content_item_kinds":["hooks.additional_context"],"content_item_metadata":[{"provenance":{"type":"harness","hook":true}}]}},"metadata":{"history_sequence":8,"sampled_through_sequence":0,"client_authored":false,"model_search_state":"unused"}}"#;

const TURN_ABORTED_NOTE: &str = r#"{"timestamp":"2026-12-03T00:14:50.001Z","ordinal":32,"type":"response_item","payload":{"type":"message","id":"msg_01a0000000000000000000000032","role":"developer","content":[{"type":"input_text","text":"<turn_aborted>\nThe garden turn was interrupted.\n</turn_aborted>"}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256890.001,"content_item_kinds":["generic.turn_aborted"],"content_item_metadata":[{"provenance":{"type":"harness","hook":false}}]}},"metadata":{"history_sequence":20,"sampled_through_sequence":15,"client_authored":false,"model_search_state":"unused"}}"#;

#[test]
fn developer_parts_from_a_hook_or_an_interrupt_are_custom_messages_and_other_developer_text_is_not_read()
 {
    let legacy_developer = r#"{"timestamp":"2026-12-03T00:29:13.100Z","type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"<turn_aborted>Legacy developer text.</turn_aborted>"}]}}"#;
    assert_eq!(
        rows(&[META, DEVELOPER, HOOK, TURN_ABORTED_NOTE]),
        [
            entry("13", None, "2026-12-03T00:14:37.213Z", EntryKind::Other),
            block("13", 1, Kind::CustomMessage, "Harbor hook context."),
            entry(
                "32",
                Some("13"),
                "2026-12-03T00:14:50.001Z",
                EntryKind::Other
            ),
            block(
                "32",
                1,
                Kind::CustomMessage,
                "<turn_aborted>\nThe garden turn was interrupted.\n</turn_aborted>"
            ),
        ]
    );
    assert_eq!(rows(&[LEGACY_META, legacy_developer]), []);
}

const LEGACY_CONTEXT: &str = r##"{"timestamp":"2026-12-03T00:29:13.105Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /work/garden\n\n<INSTRUCTIONS>\nAgents notes.\n</INSTRUCTIONS>"},{"type":"input_text","text":"<environment_context>\n  <cwd>/work/garden</cwd>\n</environment_context>"}]}}"##;

#[test]
fn without_kinds_a_part_that_starts_with_a_harness_block_is_a_custom_message() {
    assert_eq!(
        rows(&[LEGACY_META, LEGACY_CONTEXT, LEGACY_USER]),
        [
            entry("2", None, "2026-12-03T00:29:13.105Z", EntryKind::Other),
            block(
                "2",
                1,
                Kind::CustomMessage,
                "# AGENTS.md instructions for /work/garden\n\n<INSTRUCTIONS>\nAgents notes.\n</INSTRUCTIONS>"
            ),
            block(
                "2",
                2,
                Kind::CustomMessage,
                "<environment_context>\n  <cwd>/work/garden</cwd>\n</environment_context>"
            ),
            entry(
                "3",
                Some("2"),
                "2026-12-03T00:29:13.112Z",
                EntryKind::Message(Role::User)
            ),
            block("3", 1, Kind::User, "Legacy harbor question."),
        ]
    );
}

#[test]
fn without_kinds_each_harness_marker_of_codex_makes_a_custom_message_in_its_exact_case() {
    let markers = [
        "# AGENTS.md instructions for /work/garden",
        "<environment_context>",
        "<external_harbor>tide</external_harbor>",
        "<agent_message_board_notification>",
        "<skill>",
        "<user_shell_command>",
        "<turn_aborted>",
        "<subagent_notification>",
        "<codex_internal_context source=\"goal\">",
        "<goal_context>",
        "<recommended_plugins>",
        "<hook_prompt hook_run_id=\"run-1\">",
        "Warning: The maximum number of unified exec processes you can keep open is 8.",
        "Warning: Your account was flagged for potentially high-risk cyber activity.",
        "Warning: apply_patch was requested via exec_command.",
    ];
    for marker in markers {
        let text = format!(" \n{marker} harbor");
        let line = serde_json::json!({
            "timestamp": "2026-12-03T00:29:13.105Z",
            "type": "response_item",
            "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]}
        })
        .to_string();
        assert_eq!(
            rows(&[LEGACY_META, &line]),
            [
                entry("2", None, "2026-12-03T00:29:13.105Z", EntryKind::Other),
                block("2", 1, Kind::CustomMessage, &text),
            ],
            "{marker}"
        );
    }
    for typed in [
        "# agents.md instructions for /work/garden",
        "<ENVIRONMENT_CONTEXT>",
        "Harbor <skill> in the middle",
    ] {
        let line = serde_json::json!({
            "timestamp": "2026-12-03T00:29:13.105Z",
            "type": "response_item",
            "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": typed}]}
        })
        .to_string();
        assert_eq!(
            rows(&[LEGACY_META, &line]),
            [
                entry(
                    "2",
                    None,
                    "2026-12-03T00:29:13.105Z",
                    EntryKind::Message(Role::User)
                ),
                block("2", 1, Kind::User, typed),
            ],
            "{typed}"
        );
    }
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
