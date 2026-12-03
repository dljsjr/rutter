use rutter::block::Kind;
use rutter::harness::{Boundary, EntryKind, FileRead, Harness, Role, Row, SessionRow, Tool};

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
        tool: Option<Mark>,
    },
}

#[derive(Debug, PartialEq)]
enum Mark {
    Call { id: String, name: String },
    Result { call_id: String, error: bool },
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
                Row::Block(block) => Read::Block {
                    entry: block.entry_id.into(),
                    ordinal: block.ordinal,
                    kind: block.kind,
                    text: block.text.into(),
                    tool: block.tool.map(|tool| match tool {
                        Tool::Call { id, name } => Mark::Call {
                            id: id.into(),
                            name: name.into(),
                        },
                        Tool::Result { call_id, error } => Mark::Result {
                            call_id: call_id.into(),
                            error,
                        },
                    }),
                },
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
        tool: None,
    }
}

fn call(entry: &str, ordinal: u32, text: &str, id: &str, name: &str) -> Read {
    Read::Block {
        entry: entry.into(),
        ordinal,
        kind: Kind::ToolCall,
        text: text.into(),
        tool: Some(Mark::Call {
            id: id.into(),
            name: name.into(),
        }),
    }
}

fn result(entry: &str, ordinal: u32, text: &str, call_id: &str, error: bool) -> Read {
    Read::Block {
        entry: entry.into(),
        ordinal,
        kind: Kind::ToolResult,
        text: text.into(),
        tool: Some(Mark::Result {
            call_id: call_id.into(),
            error,
        }),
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

#[test]
fn the_plain_text_of_an_agent_message_is_a_custom_message_and_its_encrypted_part_is_not_read() {
    let task = r#"{"timestamp":"2026-12-03T00:15:05.112Z","ordinal":9,"type":"response_item","payload":{"type":"agent_message","id":"amsg_01a00000000070008000000000000009","author":"/root","recipient":"/root/harbor_wall","content":[{"type":"input_text","text":"Message Type: NEW_TASK\nTask name: /root/harbor_wall\nSender: /root\nPayload:\n"},{"type":"encrypted_content","encrypted_content":"gAAAAAencrypted-placeholder"}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256905.112,"content_item_metadata":[{"provenance":{"type":"tool","namespace":"collaboration"}},{"provenance":{"type":"tool","namespace":"collaboration"}}]}},"metadata":{"history_sequence":4,"sampled_through_sequence":0,"client_authored":false,"model_search_state":"unused"}}"#;
    let encrypted = r#"{"timestamp":"2026-12-03T00:15:06.000Z","ordinal":10,"type":"response_item","payload":{"type":"agent_message","author":"/root","recipient":"/root/harbor_gate","content":[{"type":"encrypted_content","encrypted_content":"gAAAAAencrypted-placeholder"}]}}"#;
    assert_eq!(
        rows(&[META, task, encrypted]),
        [
            entry("9", None, "2026-12-03T00:15:05.112Z", EntryKind::Other),
            block(
                "9",
                1,
                Kind::CustomMessage,
                "Message Type: NEW_TASK\nTask name: /root/harbor_wall\nSender: /root\nPayload:\n"
            ),
        ]
    );
}

#[test]
fn the_summary_and_content_text_of_reasoning_are_thinking_blocks_and_encrypted_reasoning_gives_none()
 {
    let reasoning = r#"{"timestamp":"2026-12-03T00:16:13.025Z","ordinal":16,"type":"response_item","payload":{"type":"reasoning","id":"rs_01a0000000000000000000000016","summary":[{"type":"summary_text","text":"**Weighing the harbor tide**"},{"type":"summary_text","text":""},{"type":"summary_text","text":"Garden first."}],"content":[{"type":"reasoning_text","text":"Raw harbor thought."}],"encrypted_content":"gAAAAAencrypted-placeholder","internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1"}},"metadata":{"history_sequence":9,"sampled_through_sequence":7,"client_authored":false,"model_search_state":"unused"}}"#;
    let encrypted = r#"{"timestamp":"2026-12-03T00:29:16.863Z","type":"response_item","payload":{"type":"reasoning","summary":[],"encrypted_content":"gAAAAAencrypted-placeholder"}}"#;
    assert_eq!(
        rows(&[META, reasoning]),
        [
            entry(
                "16",
                None,
                "2026-12-03T00:16:13.025Z",
                EntryKind::Message(Role::Assistant)
            ),
            block("16", 1, Kind::Thinking, "**Weighing the harbor tide**"),
            block("16", 2, Kind::Thinking, "Garden first."),
            block("16", 3, Kind::Thinking, "Raw harbor thought."),
        ]
    );
    assert_eq!(rows(&[LEGACY_META, encrypted]), []);
}

#[test]
fn the_event_copies_of_user_assistant_and_reasoning_text_give_no_block() {
    let paginated = [
        META,
        r#"{"timestamp":"2026-12-03T00:14:37.562Z","ordinal":12,"type":"event_msg","payload":{"type":"item_completed","thread_id":"01a00000-0000-7000-8000-000000000001","turn_id":"01a00000-0000-7000-8000-0000000000a1","item":{"type":"UserMessage","id":"01a00000-0000-7000-8000-0000000000b1","content":[{"type":"text","text":"Plan the harbor garden.","text_elements":[]}]},"started_at_ms":1796256877562,"completed_at_ms":1796256877562}}"#,
        r#"{"timestamp":"2026-12-03T00:14:39.049Z","ordinal":13,"type":"event_msg","payload":{"type":"item_completed","thread_id":"01a00000-0000-7000-8000-000000000001","turn_id":"01a00000-0000-7000-8000-0000000000a1","item":{"type":"AgentMessage","id":"msg_0a00000000000000000000000000000000000000000000000016","content":[{"type":"Text","text":"Bright garden lantern."}],"phase":"final_answer"},"content_token_count":4,"started_at_ms":1796256878545,"completed_at_ms":1796256879049}}"#,
        r#"{"timestamp":"2026-12-03T00:16:13.020Z","ordinal":15,"type":"event_msg","payload":{"type":"item_completed","thread_id":"01a00000-0000-7000-8000-000000000001","turn_id":"01a00000-0000-7000-8000-0000000000a1","item":{"type":"Reasoning","id":"rs_01a0000000000000000000000016","summary_text":["Weighing the harbor tide"],"raw_content":[]},"started_at_ms":1796256973020,"completed_at_ms":1796256973020}}"#,
    ];
    let legacy = [
        LEGACY_META,
        r#"{"timestamp":"2026-12-03T00:29:13.112Z","type":"event_msg","payload":{"type":"user_message","message":"Legacy harbor question.","images":[],"local_images":[],"text_elements":[]}}"#,
        r#"{"timestamp":"2026-12-03T00:29:17.531Z","type":"event_msg","payload":{"type":"agent_message","message":"Legacy garden answer.","phase":"final_answer","memory_citation":null}}"#,
        r#"{"timestamp":"2026-12-03T00:29:17.540Z","type":"event_msg","payload":{"type":"agent_reasoning","text":"Legacy harbor reasoning."}}"#,
    ];
    assert_eq!(rows(&paginated), []);
    assert_eq!(rows(&legacy), []);
}

const EXEC_CALL: &str = r#"{"timestamp":"2026-12-03T00:14:39.474Z","ordinal":15,"type":"response_item","payload":{"type":"custom_tool_call","id":"ctc_0a00000000000000000000000000000000000000000000000015","status":"completed","call_id":"call_harbor_ls","name":"exec","input":"text(await tools.exec_command({cmd:'ls harbor'}))\n","internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256879.016}},"metadata":{"history_sequence":9,"sampled_through_sequence":7,"client_authored":false,"model_search_state":"unused"}}"#;

#[test]
fn a_custom_tool_call_is_a_tool_call_block_of_its_name_and_input_marked_with_its_call_id() {
    assert_eq!(
        rows(&[META, EXEC_CALL]),
        [
            entry(
                "15",
                None,
                "2026-12-03T00:14:39.474Z",
                EntryKind::Message(Role::Assistant)
            ),
            call(
                "15",
                1,
                "exec text(await tools.exec_command({cmd:'ls harbor'}))\n",
                "call_harbor_ls",
                "exec"
            ),
        ]
    );
}

const EXEC_OUTPUT: &str = r#"{"timestamp":"2026-12-03T00:14:40.401Z","ordinal":18,"type":"response_item","payload":{"type":"custom_tool_call_output","id":"ctco_01a00000-0000-7000-8000-000000000018","call_id":"call_harbor_ls","output":[{"type":"input_text","text":"Script completed\nWall time 0.0 seconds\nOutput:\n"},{"type":"input_image","image_url":"data:image/png;base64,AAAA"},{"type":"input_text","text":""},{"type":"input_text","text":"harbor.txt\n"}],"internal_chat_message_metadata_passthrough":{"turn_id":"01a00000-0000-7000-8000-0000000000a1","create_time":1796256880.401}},"metadata":{"history_sequence":10,"sampled_through_sequence":7,"client_authored":false,"fallback_token_limit_override":12000,"model_search_state":"unused"}}"#;

#[test]
fn the_text_parts_of_a_tool_output_are_tool_result_blocks_marked_with_its_call_id() {
    let running = r#"{"timestamp":"2026-12-03T00:24:07.394Z","ordinal":26,"type":"response_item","payload":{"type":"custom_tool_call_output","id":"ctco_01a00000-0000-7000-8000-000000000026","call_id":"call_harbor_sleep","output":"Script running with cell ID 3\nWall time 1.0 seconds\nOutput:\n"}}"#;
    assert_eq!(
        rows(&[META, EXEC_OUTPUT, running]),
        [
            entry("18", None, "2026-12-03T00:14:40.401Z", EntryKind::Other),
            result(
                "18",
                1,
                "Script completed\nWall time 0.0 seconds\nOutput:\n",
                "call_harbor_ls",
                false
            ),
            result("18", 2, "harbor.txt\n", "call_harbor_ls", false),
            entry(
                "26",
                Some("18"),
                "2026-12-03T00:24:07.394Z",
                EntryKind::Other
            ),
            result(
                "26",
                1,
                "Script running with cell ID 3\nWall time 1.0 seconds\nOutput:\n",
                "call_harbor_sleep",
                false
            ),
        ]
    );
}

#[test]
fn a_function_call_is_a_tool_call_block_of_its_namespaced_name_and_decoded_arguments() {
    let lines = [
        META,
        r#"{"timestamp":"2026-12-03T00:15:04.683Z","ordinal":15,"type":"response_item","payload":{"type":"function_call","status":"completed","id":"fc_0a00000000000000000000000000000000000000000000000015","name":"spawn_agent","namespace":"collaboration","arguments":"{\"task_name\":\"harbor_wall\",\"fork_turns\":\"none\",\"note\":\"tide\\u00e9\"}","call_id":"call_spawn_wall"}}"#,
        r#"{"timestamp":"2026-12-03T00:15:05.000Z","ordinal":16,"type":"response_item","payload":{"type":"function_call","name":"mcp__garden__notes_read","namespace":"mcp__garden__notes","arguments":"{}","call_id":"call_notes"}}"#,
        r#"{"timestamp":"2026-12-03T00:15:06.000Z","ordinal":17,"type":"response_item","payload":{"type":"function_call","name":"wait","arguments":"not json {","call_id":"call_wait"}}"#,
    ];
    assert_eq!(
        rows(&lines),
        [
            entry(
                "15",
                None,
                "2026-12-03T00:15:04.683Z",
                EntryKind::Message(Role::Assistant)
            ),
            call(
                "15",
                1,
                r#"collaboration.spawn_agent {"task_name":"harbor_wall","fork_turns":"none","note":"tideé"}"#,
                "call_spawn_wall",
                "collaboration.spawn_agent"
            ),
            entry(
                "16",
                Some("15"),
                "2026-12-03T00:15:05.000Z",
                EntryKind::Message(Role::Assistant)
            ),
            call(
                "16",
                1,
                "mcp__garden__notes_read {}",
                "call_notes",
                "mcp__garden__notes_read"
            ),
            entry(
                "17",
                Some("16"),
                "2026-12-03T00:15:06.000Z",
                EntryKind::Message(Role::Assistant)
            ),
            call("17", 1, "wait not json {", "call_wait", "wait"),
        ]
    );
}

#[test]
fn a_function_output_gives_tool_result_blocks_and_a_tool_search_output_gives_none() {
    let lines = [
        META,
        r#"{"timestamp":"2026-12-03T00:15:04.735Z","ordinal":18,"type":"response_item","payload":{"type":"function_call_output","id":"fco_01a00000-0000-7000-8000-000000000018","call_id":"call_spawn_wall","output":"{\"task_name\":\"/root/harbor_wall\"}"}}"#,
        r#"{"timestamp":"2026-12-03T00:15:04.800Z","ordinal":19,"type":"response_item","payload":{"type":"function_call_output","call_id":"call_notes","output":[{"type":"input_text","text":"Garden note one."},{"type":"encrypted_content","encrypted_content":"gAAAAAencrypted-placeholder"}]}}"#,
        r#"{"timestamp":"2026-12-03T00:15:04.900Z","ordinal":20,"type":"response_item","payload":{"type":"tool_search_output","call_id":"call_search_tools","status":"completed","execution":"client","tools":[{"type":"function","name":"harbor_tool"}]}}"#,
    ];
    assert_eq!(
        rows(&lines),
        [
            entry("18", None, "2026-12-03T00:15:04.735Z", EntryKind::Other),
            result(
                "18",
                1,
                r#"{"task_name":"/root/harbor_wall"}"#,
                "call_spawn_wall",
                false
            ),
            entry(
                "19",
                Some("18"),
                "2026-12-03T00:15:04.800Z",
                EntryKind::Other
            ),
            result("19", 1, "Garden note one.", "call_notes", false),
        ]
    );
}

#[test]
fn calls_of_the_built_in_tools_are_tool_call_blocks_named_by_their_type() {
    let lines = [
        META,
        r#"{"timestamp":"2026-12-03T00:16:00.000Z","ordinal":30,"type":"response_item","payload":{"type":"local_shell_call","id":"lsh_harbor","call_id":"call_local_shell","status":"completed","action":{"type":"exec","command":["ls","harbor"],"working_directory":"/work/harbor","timeout_ms":null,"env":null,"user":null}}}"#,
        r#"{"timestamp":"2026-12-03T00:16:01.000Z","ordinal":31,"type":"response_item","payload":{"type":"local_shell_call","id":"lsh_garden","call_id":null,"status":"completed","action":{"type":"exec","command":["pwd"]}}}"#,
        r#"{"timestamp":"2026-12-03T00:16:02.000Z","ordinal":32,"type":"response_item","payload":{"type":"web_search_call","id":"ws_harbor","status":"completed","action":{"type":"search","query":"harbor tides"}}}"#,
        r#"{"timestamp":"2026-12-03T00:16:03.000Z","ordinal":33,"type":"response_item","payload":{"type":"tool_search_call","call_id":"call_search_tools","status":"completed","execution":"client","arguments":{"query":"garden"}}}"#,
        r#"{"timestamp":"2026-12-03T00:16:04.000Z","ordinal":34,"type":"response_item","payload":{"type":"image_generation_call","id":"ig_lantern","status":"completed","revised_prompt":"A harbor lantern at dusk","result":"aW1hZ2UtcGxhY2Vob2xkZXI="}}"#,
    ];
    let assistant = |id: &str, parent: &str, timestamp: &str| {
        entry(
            id,
            Some(parent).filter(|parent| !parent.is_empty()),
            timestamp,
            EntryKind::Message(Role::Assistant),
        )
    };
    assert_eq!(
        rows(&lines),
        [
            assistant("30", "", "2026-12-03T00:16:00.000Z"),
            call(
                "30",
                1,
                r#"local_shell {"type":"exec","command":["ls","harbor"],"working_directory":"/work/harbor","timeout_ms":null,"env":null,"user":null}"#,
                "call_local_shell",
                "local_shell"
            ),
            assistant("31", "30", "2026-12-03T00:16:01.000Z"),
            call(
                "31",
                1,
                r#"local_shell {"type":"exec","command":["pwd"]}"#,
                "lsh_garden",
                "local_shell"
            ),
            assistant("32", "31", "2026-12-03T00:16:02.000Z"),
            call(
                "32",
                1,
                r#"web_search {"type":"search","query":"harbor tides"}"#,
                "ws_harbor",
                "web_search"
            ),
            assistant("33", "32", "2026-12-03T00:16:03.000Z"),
            call(
                "33",
                1,
                r#"tool_search {"query":"garden"}"#,
                "call_search_tools",
                "tool_search"
            ),
            assistant("34", "33", "2026-12-03T00:16:04.000Z"),
            call(
                "34",
                1,
                "image_generation A harbor lantern at dusk",
                "ig_lantern",
                "image_generation"
            ),
        ]
    );
}

const DIRECT_CALL: &str = r#"{"timestamp":"2026-12-03T00:17:00.000Z","ordinal":40,"type":"response_item","payload":{"type":"function_call","status":"completed","id":"fc_0a00000000000000000000000000000000000000000000000040","name":"exec_command","arguments":"{\"cmd\":\"cat harbor-missing.txt\"}","call_id":"call_direct_cat"}}"#;

const DIRECT_OUTPUT: &str = r#"{"timestamp":"2026-12-03T00:17:00.200Z","ordinal":43,"type":"response_item","payload":{"type":"function_call_output","id":"fco_01a00000-0000-7000-8000-000000000043","call_id":"call_direct_cat","output":"cat: harbor-missing.txt: No such file or directory\n"}}"#;

fn command_execution(ordinal: u32, id: &str, status: &str, output: &str) -> String {
    serde_json::json!({
        "timestamp": format!("2026-12-03T00:17:00.{ordinal:03}Z"),
        "ordinal": ordinal,
        "type": "event_msg",
        "payload": {
            "type": "item_completed",
            "thread_id": "01a00000-0000-7000-8000-000000000001",
            "turn_id": "01a00000-0000-7000-8000-0000000000a1",
            "item": {
                "type": "CommandExecution", "id": id, "process_id": "4242",
                "command": ["/bin/zsh", "-lc", "cat harbor-missing.txt"],
                "cwd": "file:///work/harbor",
                "parsed_cmd": [{"type": "read", "cmd": "cat harbor-missing.txt", "name": "harbor-missing.txt", "path": "harbor-missing.txt"}],
                "source": "unified_exec_startup", "status": status,
                "aggregated_output": output, "exit_code": 1,
                "duration": {"secs": 0, "nanos": 3834}
            },
            "started_at_ms": 1796257020100u64, "completed_at_ms": 1796257020100u64
        }
    })
    .to_string()
}

fn direct_result(error: bool) -> [Read; 2] {
    [
        entry(
            "43",
            Some("40"),
            "2026-12-03T00:17:00.200Z",
            EntryKind::Other,
        ),
        result(
            "43",
            1,
            "cat: harbor-missing.txt: No such file or directory\n",
            "call_direct_cat",
            error,
        ),
    ]
}

#[test]
fn a_direct_call_whose_outcome_item_with_its_call_id_failed_has_an_error_result() {
    let failed = command_execution(
        41,
        "call_direct_cat",
        "failed",
        "cat: harbor-missing.txt: No such file or directory\n",
    );
    let rows = rows(&[META, DIRECT_CALL, &failed, DIRECT_OUTPUT]);
    assert_eq!(rows[2..], direct_result(true));
}

#[test]
fn each_failure_that_codex_records_for_a_direct_call_marks_its_result_and_successes_do_not() {
    let event = |payload: serde_json::Value| {
        serde_json::json!({"timestamp": "2026-12-03T00:17:00.100Z", "ordinal": 41, "type": "event_msg", "payload": payload})
            .to_string()
    };
    let item = |item: serde_json::Value| {
        event(
            serde_json::json!({"type": "item_completed", "thread_id": "01a00000-0000-7000-8000-000000000001", "turn_id": "01a00000-0000-7000-8000-0000000000a1", "item": item}),
        )
    };
    let mcp = |status: &str, result: serde_json::Value| {
        item(
            serde_json::json!({"type": "McpToolCall", "id": "call_direct_cat", "server": "garden", "tool": "notes", "arguments": {}, "status": status, "result": result}),
        )
    };
    let patch = |success: bool, status: &str| {
        event(
            serde_json::json!({"type": "patch_apply_end", "call_id": "call_direct_cat", "turn_id": "01a00000-0000-7000-8000-0000000000a1", "stdout": "", "stderr": "Harbor patch rejected.", "success": success, "changes": {}, "status": status}),
        )
    };
    let mcp_end = |result: serde_json::Value| {
        event(
            serde_json::json!({"type": "mcp_tool_call_end", "call_id": "call_direct_cat", "turn_id": "01a00000-0000-7000-8000-0000000000a1", "invocation": {"server": "garden", "tool": "notes", "arguments": {}}, "duration": {"secs": 0, "nanos": 5}, "result": result}),
        )
    };
    let text = serde_json::json!([{"type": "text", "text": "Garden notes missing."}]);
    for (outcome, error) in [
        (
            command_execution(41, "call_direct_cat", "declined", ""),
            true,
        ),
        (
            command_execution(41, "call_direct_cat", "completed", "harbor\n"),
            false,
        ),
        (command_execution(41, "call_other", "failed", ""), false),
        (
            mcp(
                "completed",
                serde_json::json!({"content": text, "isError": true}),
            ),
            true,
        ),
        (
            mcp(
                "completed",
                serde_json::json!({"content": text, "is_error": true}),
            ),
            true,
        ),
        (mcp("failed", serde_json::json!(null)), true),
        (
            mcp(
                "completed",
                serde_json::json!({"content": text, "isError": false}),
            ),
            false,
        ),
        (patch(false, "failed"), true),
        (patch(true, "completed"), false),
        (
            mcp_end(serde_json::json!({"Err": "Garden server gone."})),
            true,
        ),
        (
            mcp_end(serde_json::json!({"Ok": {"content": text, "isError": true}})),
            true,
        ),
        (
            mcp_end(serde_json::json!({"Ok": {"content": text, "is_error": true}})),
            true,
        ),
        (
            mcp_end(serde_json::json!({"Ok": {"content": text, "isError": false}})),
            false,
        ),
    ] {
        let rows = rows(&[META, DIRECT_CALL, &outcome, DIRECT_OUTPUT]);
        assert_eq!(rows[2..], direct_result(error), "{outcome}");
    }
}

#[test]
fn an_outcome_item_after_the_output_of_its_call_changes_nothing() {
    let late = command_execution(44, "call_direct_cat", "failed", "late harbor failure\n");
    let rows = rows(&[META, DIRECT_CALL, DIRECT_OUTPUT, &late]);
    assert_eq!(rows[2..], direct_result(false));
}

fn exec_result(error: bool, failures: &[&str]) -> Vec<Read> {
    let mut rows = vec![
        entry(
            "18",
            Some("15"),
            "2026-12-03T00:14:40.401Z",
            EntryKind::Other,
        ),
        result(
            "18",
            1,
            "Script completed\nWall time 0.0 seconds\nOutput:\n",
            "call_harbor_ls",
            error,
        ),
        result("18", 2, "harbor.txt\n", "call_harbor_ls", error),
    ];
    rows.extend(
        failures
            .iter()
            .zip(3..)
            .map(|(text, ordinal)| result("18", ordinal, text, "call_harbor_ls", error)),
    );
    rows
}

#[test]
fn a_failed_command_inside_an_exec_call_marks_its_result_and_adds_the_command_output_as_a_last_block()
 {
    let failed = command_execution(
        17,
        "exec-0e86a0b2-0000-4000-8000-000000000017",
        "failed",
        "cat: harbor-missing.txt: No such file or directory\n",
    );
    let rows = rows(&[META, EXEC_CALL, &failed, EXEC_OUTPUT]);
    assert_eq!(
        rows[2..],
        exec_result(
            true,
            &["cat: harbor-missing.txt: No such file or directory\n"]
        )
    );
}

#[test]
fn the_script_failed_header_of_codex_marks_the_result_of_an_exec_call_only() {
    let failed_output = |call_id: &str| {
        serde_json::json!({
            "timestamp": "2026-12-03T00:14:40.401Z", "ordinal": 18, "type": "response_item",
            "payload": {"type": "custom_tool_call_output", "call_id": call_id, "output": [
                {"type": "input_text", "text": "Script failed\nWall time 0.0 seconds\nOutput:\n"},
                {"type": "input_text", "text": "Script error:\napply_patch verification failed: garden.txt missing"}
            ]}
        })
        .to_string()
    };
    let patch_call = EXEC_CALL
        .replace(r#""name":"exec""#, r#""name":"apply_patch""#)
        .replace("call_harbor_ls", "call_patch");
    for (call, call_id, error) in [
        (EXEC_CALL.to_owned(), "call_harbor_ls", true),
        (patch_call, "call_patch", false),
    ] {
        let output = failed_output(call_id);
        let rows = rows(&[META, &call, &output]);
        assert_eq!(
            rows[2..],
            [
                entry(
                    "18",
                    Some("15"),
                    "2026-12-03T00:14:40.401Z",
                    EntryKind::Other
                ),
                result(
                    "18",
                    1,
                    "Script failed\nWall time 0.0 seconds\nOutput:\n",
                    call_id,
                    error
                ),
                result(
                    "18",
                    2,
                    "Script error:\napply_patch verification failed: garden.txt missing",
                    call_id,
                    error
                ),
            ],
            "{call_id}"
        );
    }
}

#[test]
fn the_successful_calls_of_a_script_add_nothing_to_its_result() {
    let completed = command_execution(
        17,
        "exec-79fa0b2c-0000-4000-8000-000000000017",
        "completed",
        "harbor.txt\n",
    );
    let rows = rows(&[META, EXEC_CALL, &completed, EXEC_OUTPUT]);
    assert_eq!(rows[2..], exec_result(false, &[]));
}

#[test]
fn each_failed_inner_call_adds_the_failure_text_that_codex_recorded_in_the_order_of_the_calls() {
    let event = |ordinal: u32, payload: serde_json::Value| {
        serde_json::json!({"timestamp": "2026-12-03T00:14:40.100Z", "ordinal": ordinal, "type": "event_msg", "payload": payload})
            .to_string()
    };
    let item = |item: serde_json::Value| {
        event(
            16,
            serde_json::json!({"type": "item_completed", "thread_id": "01a00000-0000-7000-8000-000000000001", "turn_id": "01a00000-0000-7000-8000-0000000000a1", "item": item}),
        )
    };
    let file_change = |stdout: &str, stderr: &str| {
        item(
            serde_json::json!({"type": "FileChange", "id": "exec-c875-0000-4000-8000-000000000016", "changes": {"/work/harbor/garden.txt": {"type": "add", "content": "rose\n"}}, "status": "failed", "stdout": stdout, "stderr": stderr}),
        )
    };
    let mcp = |error: serde_json::Value, result: serde_json::Value| {
        item(
            serde_json::json!({"type": "McpToolCall", "id": "exec-aa11-0000-4000-8000-000000000016", "server": "garden", "tool": "notes", "arguments": {"page": 2}, "readOnlyHint": true, "status": "failed", "result": result, "error": error, "duration": {"secs": 0, "nanos": 5}}),
        )
    };
    let patch = |stdout: &str, stderr: &str| {
        event(
            16,
            serde_json::json!({"type": "patch_apply_end", "call_id": "exec-1fd7-0000-4000-8000-000000000016", "turn_id": "01a00000-0000-7000-8000-0000000000a1", "stdout": stdout, "stderr": stderr, "success": false, "changes": {}, "status": "failed"}),
        )
    };
    let mcp_end = |result: serde_json::Value| {
        event(
            16,
            serde_json::json!({"type": "mcp_tool_call_end", "call_id": "exec-aa12-0000-4000-8000-000000000016", "turn_id": "01a00000-0000-7000-8000-0000000000a1", "invocation": {"server": "garden", "tool": "notes", "arguments": {}}, "duration": {"secs": 0, "nanos": 5}, "result": result}),
        )
    };
    let content = serde_json::json!([
        {"type": "text", "text": "Garden page missing."},
        {"type": "image", "data": "AAAA", "mimeType": "image/png"},
        {"type": "text", "text": "Try page one."}
    ]);
    let declined = command_execution(17, "exec-0e86-0000-4000-8000-000000000017", "declined", "");
    for (outcomes, failures) in [
        (
            vec![file_change("Partial harbor patch.", "Garden file locked.")],
            vec!["Garden file locked."],
        ),
        (
            vec![file_change("Harbor patch rejected.", "")],
            vec!["Harbor patch rejected."],
        ),
        (
            vec![mcp(
                serde_json::json!({"message": "Garden server timed out."}),
                serde_json::json!(null),
            )],
            vec!["Garden server timed out."],
        ),
        (
            vec![mcp(
                serde_json::json!(null),
                serde_json::json!({"content": content, "isError": true}),
            )],
            vec!["Garden page missing.", "Try page one."],
        ),
        (
            vec![patch("", "Harbor hunk failed.")],
            vec!["Harbor hunk failed."],
        ),
        (
            vec![patch("Harbor hunk skipped.", "")],
            vec!["Harbor hunk skipped."],
        ),
        (
            vec![mcp_end(serde_json::json!({"Err": "Garden server gone."}))],
            vec!["Garden server gone."],
        ),
        (
            vec![mcp_end(
                serde_json::json!({"Ok": {"content": content, "is_error": true}}),
            )],
            vec!["Garden page missing.", "Try page one."],
        ),
        (vec![declined.clone()], vec![]),
        (
            vec![
                patch("", "Harbor hunk failed."),
                declined,
                file_change("Harbor patch rejected.", ""),
            ],
            vec!["Harbor hunk failed.", "Harbor patch rejected."],
        ),
    ] {
        let mut lines = vec![META, EXEC_CALL];
        lines.extend(outcomes.iter().map(String::as_str));
        lines.push(EXEC_OUTPUT);
        assert_eq!(
            rows(&lines)[2..],
            exec_result(true, &failures),
            "{outcomes:?}"
        );
    }
}

#[test]
fn a_command_that_ends_after_the_output_of_its_exec_call_changes_nothing() {
    let late = command_execution(
        45,
        "exec-f89d-0000-4000-8000-000000000045",
        "failed",
        "harbor sleep killed\n",
    );
    let rows = rows(&[META, EXEC_CALL, EXEC_OUTPUT, &late]);
    assert_eq!(rows[2..], exec_result(false, &[]));
}

#[test]
fn an_outcome_without_a_matching_call_belongs_to_the_latest_exec_call_that_is_still_open() {
    let second_call = EXEC_CALL
        .replace("call_harbor_ls", "call_harbor_cat")
        .replace(r#""ordinal":15"#, r#""ordinal":16"#);
    let second_output = EXEC_OUTPUT
        .replace("call_harbor_ls", "call_harbor_cat")
        .replace(r#""ordinal":18"#, r#""ordinal":19"#);
    let failed = command_execution(
        17,
        "exec-0e86-0000-4000-8000-000000000017",
        "failed",
        "cat: garden: No such file\n",
    );
    let after_close = command_execution(
        20,
        "exec-0e86-0000-4000-8000-000000000020",
        "failed",
        "ls: harbor: Permission denied\n",
    );
    let rows = rows(&[
        META,
        EXEC_CALL,
        &second_call,
        &failed,
        &second_output,
        &after_close,
        EXEC_OUTPUT,
    ]);
    let second: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Read::Block {
                entry,
                text,
                tool: Some(Mark::Result { call_id, error }),
                ..
            } => Some((entry.as_str(), call_id.as_str(), *error, text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        second,
        [
            (
                "19",
                "call_harbor_cat",
                true,
                "Script completed\nWall time 0.0 seconds\nOutput:\n"
            ),
            ("19", "call_harbor_cat", true, "harbor.txt\n"),
            ("19", "call_harbor_cat", true, "cat: garden: No such file\n"),
            (
                "18",
                "call_harbor_ls",
                true,
                "Script completed\nWall time 0.0 seconds\nOutput:\n"
            ),
            ("18", "call_harbor_ls", true, "harbor.txt\n"),
            (
                "18",
                "call_harbor_ls",
                true,
                "ls: harbor: Permission denied\n"
            ),
        ]
    );
}

#[test]
fn an_outcome_with_the_id_of_a_direct_call_inside_an_exec_call_belongs_to_the_direct_call() {
    let failed = command_execution(41, "call_direct_cat", "failed", "cat: garden\n");
    let rows = rows(&[
        META,
        EXEC_CALL,
        DIRECT_CALL,
        &failed,
        DIRECT_OUTPUT,
        EXEC_OUTPUT,
    ]);
    let marks: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Read::Block {
                tool: Some(Mark::Result { call_id, error }),
                ..
            } => Some((call_id.as_str(), *error)),
            _ => None,
        })
        .collect();
    assert_eq!(
        marks,
        [
            ("call_direct_cat", true),
            ("call_harbor_ls", false),
            ("call_harbor_ls", false)
        ]
    );
}

#[test]
fn a_legacy_shell_call_in_code_mode_has_no_outcome_whatever_its_output_says() {
    let call = r#"{"timestamp":"2026-12-03T00:29:23.209Z","type":"response_item","payload":{"type":"custom_tool_call","status":"completed","call_id":"call_legacy_cat","name":"exec","input":"const r = await tools.exec_command({cmd:'cat garden-missing.txt'}); text(JSON.stringify({exit_code: r.exit_code, output: r.output}));\n"}}"#;
    let output = r#"{"timestamp":"2026-12-03T00:29:23.295Z","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"call_legacy_cat","output":[{"type":"input_text","text":"Script completed\nWall time 0.1 seconds\nOutput:\n"},{"type":"input_text","text":"{\"exit_code\":1,\"output\":\"cat: garden-missing.txt: No such file or directory\\n\"}"}]}}"#;
    let rows = rows(&[LEGACY_META, call, output]);
    assert_eq!(
        rows[2..],
        [
            entry("3", Some("2"), "2026-12-03T00:29:23.295Z", EntryKind::Other),
            result(
                "3",
                1,
                "Script completed\nWall time 0.1 seconds\nOutput:\n",
                "call_legacy_cat",
                false
            ),
            result(
                "3",
                2,
                r#"{"exit_code":1,"output":"cat: garden-missing.txt: No such file or directory\n"}"#,
                "call_legacy_cat",
                false
            ),
        ]
    );
}

fn task_complete(error: serde_json::Value) -> String {
    serde_json::json!({
        "timestamp": "2026-12-03T00:16:54.015Z", "ordinal": 19, "type": "event_msg",
        "payload": {
            "type": "task_complete", "root_turn_id": "01a00000-0000-7000-8000-0000000000a1",
            "turn_id": "01a00000-0000-7000-8000-0000000000a1", "last_agent_message": null,
            "error": error, "started_at": 1796257012, "completed_at": 1796257014, "duration_ms": 1999
        }
    })
    .to_string()
}

#[test]
fn the_error_of_a_task_complete_event_is_an_error_block_of_its_own_entry() {
    let failed = task_complete(
        serde_json::json!({"message": "The 'harbor-model' model does not exist.", "codex_error_info": "model_not_found"}),
    );
    assert_eq!(
        rows(&[META, USER, &failed]),
        [
            entry(
                "11",
                None,
                "2026-12-03T00:14:37.211Z",
                EntryKind::Message(Role::User)
            ),
            block("11", 1, Kind::User, "Plan the harbor garden."),
            entry(
                "19",
                Some("11"),
                "2026-12-03T00:16:54.015Z",
                EntryKind::Other
            ),
            block(
                "19",
                1,
                Kind::Error,
                "The 'harbor-model' model does not exist."
            ),
        ]
    );
}

#[test]
fn the_two_error_kinds_that_codex_treats_as_no_failure_of_the_turn_give_no_error_block() {
    for (info, block) in [
        (serde_json::json!("thread_rollback_failed"), false),
        (
            serde_json::json!({"active_turn_not_steerable": {"turn_kind": "review"}}),
            false,
        ),
        (serde_json::json!(null), true),
        (serde_json::json!("server_overloaded"), true),
        (
            serde_json::json!({"http_connection_failed": {"http_status_code": 502}}),
            true,
        ),
    ] {
        let failed = task_complete(
            serde_json::json!({"message": "Harbor turn failed.", "codex_error_info": info}),
        );
        let errors = rows(&[META, &failed])
            .into_iter()
            .filter(|row| {
                matches!(
                    row,
                    Read::Block {
                        kind: Kind::Error,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(errors, usize::from(block), "{info}");
    }
    let empty = task_complete(serde_json::json!({"message": "", "codex_error_info": "other"}));
    assert_eq!(rows(&[META, &empty]), []);
}

#[test]
fn an_aborted_turn_gives_no_error_block_and_a_task_complete_without_error_gives_no_entry() {
    let aborted = r#"{"timestamp":"2026-12-03T00:24:11.247Z","ordinal":33,"type":"event_msg","payload":{"type":"turn_aborted","root_turn_id":"01a00000-0000-7000-8000-0000000000a1","turn_id":"01a00000-0000-7000-8000-0000000000a1","reason":"budget_limited","error":{"message":"Harbor budget reached.","codex_error_info":"session_budget_exceeded"},"started_at":1796257431,"completed_at":1796257451,"duration_ms":20192}}"#;
    let completed = r#"{"timestamp":"2026-12-03T00:24:25.067Z","ordinal":44,"type":"event_msg","payload":{"type":"task_complete","root_turn_id":"01a00000-0000-7000-8000-0000000000a2","turn_id":"01a00000-0000-7000-8000-0000000000a2","last_agent_message":"ok","started_at":1796257462,"completed_at":1796257465,"duration_ms":2130}}"#;
    assert_eq!(rows(&[META, aborted, completed]), []);
}

#[test]
fn a_compacted_line_is_a_compaction_mark_that_keeps_no_entry_and_gives_no_block() {
    let compacted = r#"{"timestamp":"2026-12-03T00:23:25.028Z","ordinal":12,"type":"compacted","payload":{"message":"Harbor summary markercompacted.","replacement_history":[{"type":"message","role":"user","content":[{"type":"input_text","text":"Plan the harbor garden markercompacted."}]},{"type":"compaction","id":"cmp_01a0000000000000000000000012","encrypted_content":"gAAAAAencrypted-placeholder"}],"replacement_history_metadata":[{"history_sequence":7,"sampled_through_sequence":0,"client_authored":false,"model_search_state":"unused"},{"history_sequence":8,"sampled_through_sequence":0,"client_authored":false,"model_search_state":"unused"}],"retained_context":{"verified_answers":[],"incomplete":false,"user_messages":[{"revision":"retained_01a00000","order":0,"turn_id":"01a00000-0000-7000-8000-0000000000a1","message_id":"msg_01a0000000000000000000000011","text":"Plan the harbor garden markercompacted.","complete":true}],"user_messages_incomplete":false,"assistant_messages":[],"assistant_messages_incomplete":false,"next_order":1},"window_number":1,"first_window_id":"01a00000-0000-7000-8000-0000000000c1","previous_window_id":"01a00000-0000-7000-8000-0000000000c1","window_id":"01a00000-0000-7000-8000-0000000000c2","compaction_response_id":"resp_01a00000000070008000000000000012"}}"#;
    assert_eq!(
        rows(&[META, USER, compacted, ASSISTANT]),
        [
            entry(
                "11",
                None,
                "2026-12-03T00:14:37.211Z",
                EntryKind::Message(Role::User)
            ),
            block("11", 1, Kind::User, "Plan the harbor garden."),
            entry(
                "12",
                Some("11"),
                "2026-12-03T00:23:25.028Z",
                EntryKind::Boundary(Boundary::Compaction { first_kept: None })
            ),
            entry(
                "16",
                Some("12"),
                "2026-12-03T00:14:39.516Z",
                EntryKind::Message(Role::Assistant)
            ),
            block("16", 1, Kind::Assistant, "Bright garden lantern."),
            block("16", 2, Kind::Assistant, "Quiet harbor wall."),
        ]
    );
}

/// The line without its ordinal, as Codex wrote lines before 0.147.
fn without_ordinal(line: &str) -> String {
    let mut value: serde_json::Value = serde_json::from_str(line).unwrap();
    value.as_object_mut().unwrap().remove("ordinal");
    value.to_string()
}

#[test]
fn a_file_without_ordinals_reads_every_kind_and_mark_as_a_paginated_file_does() {
    let failed = command_execution(
        17,
        "exec-0e86-0000-4000-8000-000000000017",
        "failed",
        "cat: harbor-missing.txt: No such file or directory\n",
    );
    let reasoning = r#"{"timestamp":"2026-12-03T00:16:13.025Z","ordinal":14,"type":"response_item","payload":{"type":"reasoning","summary":[{"type":"summary_text","text":"Legacy harbor summary."}],"encrypted_content":"gAAAAAencrypted-placeholder"}}"#;
    let error = task_complete(serde_json::json!({"message": "Harbor turn failed."}));
    let compacted = r#"{"timestamp":"2026-12-03T00:23:25.028Z","ordinal":40,"type":"compacted","payload":{"message":"","replacement_history":[]}}"#;
    let paginated = [
        META,
        CONTEXT,
        USER,
        HOOK,
        reasoning,
        ASSISTANT,
        EXEC_CALL,
        &failed,
        EXEC_OUTPUT,
        &error,
        compacted,
    ];
    let legacy: Vec<String> = paginated.iter().map(|line| without_ordinal(line)).collect();
    let legacy: Vec<&str> = legacy.iter().map(String::as_str).collect();
    let by_line: Vec<Read> = rows(&paginated)
        .into_iter()
        .map(|row| {
            let line = |ordinal: &str| {
                let index = paginated
                    .iter()
                    .position(|line| line.contains(&format!("\"ordinal\":{ordinal},")))
                    .unwrap();
                (index + 1).to_string()
            };
            match row {
                Read::Entry {
                    id,
                    parent,
                    timestamp,
                    kind,
                } => Read::Entry {
                    id: line(&id),
                    parent: parent.as_deref().map(line),
                    timestamp,
                    kind,
                },
                Read::Block {
                    entry,
                    ordinal,
                    kind,
                    text,
                    tool,
                } => Read::Block {
                    entry: line(&entry),
                    ordinal,
                    kind,
                    text,
                    tool,
                },
            }
        })
        .collect();
    let read = rows(&legacy);
    assert_eq!(read, by_line);
    let kinds: std::collections::BTreeSet<String> = read
        .iter()
        .map(|row| match row {
            Read::Entry { kind, .. } => kind.clone(),
            Read::Block { kind, .. } => kind.to_string(),
        })
        .collect();
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [
            "Boundary(Compaction { first_kept: None })",
            "Message(Assistant)",
            "Message(User)",
            "Other",
            "assistant",
            "custom_message",
            "error",
            "thinking",
            "tool_call",
            "tool_result",
            "user"
        ]
    );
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
