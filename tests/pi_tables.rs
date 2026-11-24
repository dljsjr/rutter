use rutter::block::Kind;
use rutter::harness::{
    Block, Entry, EntryKind, FileRead, Harness, Role, Row as ReaderRow, SessionRow,
};
use rutter::scope::{Location, Source, list};

fn session(result: FileRead) -> Option<SessionRow> {
    match result {
        FileRead::Read { session } => session,
        FileRead::Missing => panic!("unexpected missing file"),
    }
}

#[test]
fn a_file_with_only_a_header_gives_no_sessions_row() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("empty.jsonl"), format!("{HEADER}\n")).unwrap();
    std::fs::write(
        folder.join("full.jsonl"),
        format!(
            "{HEADER}\n{}\n",
            r#"{"type":"message","id":"u","parentId":null,"timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"hello"}}"#
        ),
    )
    .unwrap();
    let files = list(&Source {
        harness: Harness::Pi,
        location: Location::Root(root.path().to_path_buf()),
    })
    .unwrap();
    let rows: Vec<_> = files
        .iter()
        .filter(|file| session(Harness::Pi.read(&file.path, |_| {}).unwrap()).is_some())
        .collect();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].path.ends_with("full.jsonl"));
}

const HEADER: &str = r#"{"type":"session","timestamp":"2026-01-01T09:00:00.000Z","cwd":"/work"}"#;
const STAMP: &str = "2026-01-01T09:00:01.000Z";

fn record(id: &str, body: &str) -> String {
    format!(r#"{{"id":"{id}","timestamp":"{STAMP}",{body}}}"#)
}

fn trace(bytes: impl AsRef<[u8]>) -> (Vec<String>, rutter::harness::FileRead) {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    let mut rows = Vec::new();
    let result = Harness::Pi
        .read(file.path(), |row| match row {
            ReaderRow::Entry(entry) => rows.push(format!("{} {:?}", entry.id, entry.kind)),
            ReaderRow::Block(block) => {
                assert_eq!(block.timestamp, STAMP);
                rows.push(format!(
                    "{} {} {}: {}",
                    block.entry_id, block.ordinal, block.kind, block.text
                ));
            }
        })
        .unwrap();
    (rows, result)
}

#[test]
fn rows_follow_file_order_with_entries_before_blocks_and_gap_free_ordinals() {
    let rows = trace([
        record("z", r#""type":"message","message":{"role":"assistant","content":[null,{"type":"image"},{"type":"text","text":"first"},{"type":"text","text":""},{"type":"thinking","thinking":"thought"},{"type":"text","text":"last"}]}"#),
        record("q", r#""type":"model_change""#),
        record("a", r#""type":"message","message":{"role":"toolResult","content":[{"type":"thinking","thinking":"hidden"},{"type":"text","text":"result"},{"type":"toolCall","name":"hidden"}]}"#),
        record("b", r#""type":"custom_message","content":"extension\ntext","message":{"role":"user","content":"ignored"}"#),
    ].join("\n")).0;
    assert_eq!(
        rows,
        [
            "z Message(Assistant)",
            "z 1 assistant: first",
            "z 2 thinking: thought",
            "z 3 assistant: last",
            "q Other",
            "a Other",
            "a 1 tool_result: result",
            "b Other",
            "b 1 custom_message: extension\ntext",
        ]
    );
}

#[test]
fn compaction_and_branch_summary_entries_carry_their_boundary() {
    let rows = trace(
        [
            record(
                "c",
                r#""type":"compaction","summary":"text","firstKeptEntryId":"k","tokensBefore":1"#,
            ),
            record(
                "n",
                r#""type":"compaction","summary":"text","firstKeptEntryId":"n","tokensBefore":1"#,
            ),
            record(
                "b",
                r#""type":"branch_summary","summary":"text","fromId":"x""#,
            ),
        ]
        .join("\n"),
    )
    .0;
    assert_eq!(
        rows,
        [
            r#"c Boundary(Compaction { first_kept: Some("k") })"#,
            "n Boundary(Compaction { first_kept: None })",
            "b Boundary(BranchSummary)",
        ]
    );
}

fn linked(id: &str, parent: Option<&str>, body: &str) -> String {
    let parent = parent.map_or("null".to_owned(), |parent| format!(r#""{parent}""#));
    format!(r#"{{"id":"{id}","parentId":{parent},"timestamp":"{STAMP}",{body}}}"#)
}

fn failed(id: &str, parent: &str, content: &str, message: &str) -> String {
    linked(
        id,
        Some(parent),
        &format!(
            r#""type":"message","message":{{"role":"assistant","content":{content},"stopReason":"error","errorMessage":"{message}"}}"#
        ),
    )
}

fn user(id: &str, parent: Option<&str>) -> String {
    linked(
        id,
        parent,
        r#""type":"message","message":{"role":"user","content":"go on"}"#,
    )
}

#[test]
fn an_error_reply_that_stops_the_agent_gives_a_last_error_block() {
    let rows = trace(
        [
            user("u", None),
            failed(
                "e",
                "u",
                r#"[{"type":"thinking","thinking":"plan"},{"type":"toolCall","id":"t","name":"read","arguments":{}}]"#,
                "429 rate limit",
            ),
            user("next", Some("e")),
        ]
        .join("\n"),
    )
    .0;
    assert_eq!(
        rows,
        [
            "u Message(User)",
            "u 1 user: go on",
            "e Message(Assistant)",
            "e 1 thinking: plan",
            "e 2 tool_call: read {}",
            "e 3 error: 429 rate limit",
            "next Message(User)",
            "next 1 user: go on",
        ]
    );
}

#[test]
fn an_error_reply_at_the_end_of_the_file_gives_an_error_block() {
    let rows = trace([user("u", None), failed("e", "u", "[]", "Internal Error")].join("\n")).0;
    assert_eq!(
        rows,
        [
            "u Message(User)",
            "u 1 user: go on",
            "e Message(Assistant)",
            "e 1 error: Internal Error",
        ]
    );
}

#[test]
fn a_retried_error_reply_gives_no_error_block_through_other_entries() {
    let rows = trace(
        [
            user("u", None),
            failed("e", "u", "[]", "WebSocket closed 1006"),
            linked("c", Some("e"), r#""type":"compaction","summary":"s","firstKeptEntryId":"u""#),
            linked("x", Some("c"), r#""type":"context_edit","targetId":"e","replacement":null"#),
            linked("m", Some("x"), r#""type":"model_change","provider":"p","modelId":"m""#),
            linked(
                "r",
                Some("m"),
                r#""type":"message","message":{"role":"toolResult","toolCallId":"t","content":"result"}"#,
            ),
            linked("n", Some("r"), r#""type":"custom_message","customType":"note","content":"note""#),
            linked(
                "ok",
                Some("n"),
                r#""type":"message","message":{"role":"assistant","content":"done","stopReason":"stop"}"#,
            ),
            user("next", Some("ok")),
        ]
        .join("\n"),
    )
    .0;
    assert!(rows.iter().all(|row| !row.contains(" error: ")), "{rows:?}");
}

#[test]
fn only_the_last_attempt_of_a_failed_run_gives_an_error_block() {
    let rows = trace(
        [
            user("u", None),
            failed("e1", "u", "[]", "first"),
            failed("e2", "e1", "[]", "second"),
            failed("e3", "e2", "[]", "third"),
            user("next", Some("e3")),
        ]
        .join("\n"),
    )
    .0;
    let errors: Vec<_> = rows.iter().filter(|row| row.contains(" error: ")).collect();
    assert_eq!(errors, ["e3 1 error: third"]);
}

#[test]
fn aborted_and_finished_replies_give_no_error_block() {
    let rows = trace(
        [
            user("u", None),
            linked(
                "a",
                Some("u"),
                r#""type":"message","message":{"role":"assistant","content":[],"stopReason":"aborted","errorMessage":"Operation aborted"}"#,
            ),
            user("v", Some("a")),
            linked(
                "s",
                Some("v"),
                r#""type":"message","message":{"role":"assistant","content":"fine","stopReason":"stop","errorMessage":"stale"}"#,
            ),
        ]
        .join("\n"),
    )
    .0;
    assert!(rows.iter().all(|row| !row.contains(" error: ")), "{rows:?}");
}

#[test]
fn session_name_uses_greatest_timestamp_ignores_null_and_keeps_first_tie() {
    let lines = [
        HEADER,
        r#"{"type":"session_info","id":"new","timestamp":"2026-01-01T10:00:00.000Z","name":"winner"}"#,
        r#"{"type":"session_info","id":"old","timestamp":"2026-01-01T09:00:00.000Z","name":"older"}"#,
        r#"{"type":"session_info","id":"tie","timestamp":"2026-01-01T10:00:00.000Z","name":"tie"}"#,
        r#"{"type":"session_info","id":"null","timestamp":"2026-01-01T11:00:00.000Z","name":null}"#,
        r#"{"type":"session_info","id":"missing","timestamp":"2026-01-01T12:00:00.000Z"}"#,
    ].join("\n");
    assert_eq!(
        session(trace(&lines).1).unwrap().name.as_deref(),
        Some("winner")
    );
    let cleared = format!(
        "{lines}\n{}",
        r#"{"type":"session_info","id":"clear","timestamp":"2026-01-01T13:00:00.000Z","name":""}"#
    );
    assert_eq!(session(trace(cleared).1).unwrap().name, None);
}

#[test]
fn tool_calls_use_compact_json_and_keep_argument_order() {
    let rows = trace(record("a", r#""type":"message","message":{"role":"assistant","content":[
        {"type":"toolCall","name":"tool","arguments":{ "z" : [1.00e+03, -0, -0.0, 1e-6, 1e-7, 1e20, 1e21, 1e999, 18446744073709551616, 1113178120592002.25], "a\u0062" : "\u00e9\/\u000b", "ab" : "second" }},
        {"type":"toolCall","name":"tool","arguments":"x\"y"},
        {"type":"toolCall","name":"tool","arguments":null},
        {"type":"toolCall","name":"tool"},
        {"type":"toolCall","arguments":{}},
        {"type":"toolCall","name":"","arguments":null},
        {"type":"toolCall","name":"","arguments":false},
        {"type":"toolCall","name":"tool","arguments":""}
    ]}"#).replace('\n', "")).0;
    assert_eq!(
        rows,
        [
            "a Message(Assistant)",
            r#"a 1 tool_call: tool {"z":[1000.0,0,-0.0,0.000001,1e-7,100000000000000000000.0,1e21,1e999,18446744073709551616,1113178120592002.2],"ab":"é/\u000B","ab":"second"}"#,
            r#"a 2 tool_call: tool "x\"y""#,
            "a 3 tool_call: tool",
            "a 4 tool_call: tool",
            "a 5 tool_call:  false",
            r#"a 6 tool_call: tool """#,
        ]
    );
}

#[test]
fn text_and_thinking_use_the_sql_text_conversion() {
    let rows = trace(record("a", r#""type":"message","message":{"role":"assistant","content":[{"type":"text","text":7,"thinking":{}},{"type":"text","text":false},{"type":"text","text":{"z":1,"a":2}},{"type":"text","text":null},{"type":"text","text":" "},{"type":"thinking","thinking":[1,2]}]}"#)).0;
    assert_eq!(
        rows,
        [
            "a Message(Assistant)",
            "a 1 assistant: 7",
            "a 2 assistant: false",
            r#"a 3 assistant: {"z":1,"a":2}"#,
            "a 4 assistant:  ",
            "a 5 thinking: [1,2]",
        ]
    );
}

#[test]
fn invalid_json_line_does_not_hide_surrounding_entries() {
    let first = record("first", r#""type":"model_change""#);
    let last = record("last", r#""type":"model_change""#);
    let invalid = record("invalid", r#""type":"model_change","data":[broken]"#);
    assert_eq!(
        trace(format!("{first}\n{invalid}\n{last}\n")).0,
        ["first Other", "last Other"]
    );
}

#[test]
fn invalid_utf8_inside_a_json_string_skips_the_line() {
    let first = record("first", r#""type":"model_change""#);
    let last = record("last", r#""type":"model_change""#);
    let mut data = format!("{first}\n").into_bytes();
    data.extend_from_slice(b"{\"id\":\"bad\",\"timestamp\":\"2026-01-01T09:00:01.000Z\",\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":\"\xff\"}}\n");
    data.extend_from_slice(last.as_bytes());
    assert_eq!(trace(data).0, ["first Other", "last Other"]);
}

#[test]
fn unpaired_surrogate_invalidates_a_line_even_in_an_ignored_field() {
    let lines = [
        record("high", r#""type":"model_change","data":"\ud800""#),
        record("low", r#""type":"model_change","data":"\udc00""#),
        record("escaped", r#""type":"model_change","data":"\\ud800""#),
        record(
            "pair",
            r#""type":"message","message":{"role":"user","content":"\ud83d\ude00"}"#,
        ),
    ];
    assert_eq!(
        trace(lines.join("\n")).0,
        ["escaped Other", "pair Message(User)", "pair 1 user: 😀"]
    );
}

#[test]
fn partial_last_line_is_skipped_but_complete_last_line_needs_no_newline() {
    let complete = record(
        "complete",
        r#""type":"message","message":{"role":"user","content":"hello"}"#,
    );
    let partial = r#"{"id":"partial","timestamp":"2026-01-01T09:00:01.000Z","type":"model_change""#;
    let expected = ["complete Message(User)", "complete 1 user: hello"];
    assert_eq!(trace(format!("{complete}\n{partial}")).0, expected);
    assert_eq!(trace(complete).0, expected);
}

#[test]
fn missing_or_null_entry_ids_or_timestamps_do_not_emit_rows() {
    let lines = [
        HEADER,
        r#"{"type":"message","timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"missing id"}}"#,
        r#"{"type":"message","id":null,"timestamp":"2026-01-01T09:00:01.000Z","message":{"role":"user","content":"null id"}}"#,
        r#"{"type":"message","id":"bad","message":{"role":"user","content":"missing timestamp"}}"#,
        r#"{"type":"message","id":"bad","timestamp":null,"message":{"role":"user","content":"null timestamp"}}"#,
    ];
    let (rows, result) = trace(lines.join("\n"));
    assert!(rows.is_empty());
    assert_eq!(session(result), None);
}

#[test]
fn nonobject_message_keeps_the_entry_without_a_role_or_blocks() {
    let lines: Vec<_> = ["17", r#""user""#, "[]", "null", r#"["user","hello"]"#]
        .into_iter()
        .enumerate()
        .map(|(id, shape)| {
            record(
                &id.to_string(),
                &format!(r#""type":"message","message":{shape}"#),
            )
        })
        .collect();
    assert_eq!(
        trace(lines.join("\n")).0,
        ["0 Other", "1 Other", "2 Other", "3 Other", "4 Other"]
    );
}

#[test]
fn nontext_nonarray_and_empty_content_keeps_the_counted_role() {
    let lines: Vec<_> = ["17", "false", "{}", "null", r#""""#]
        .into_iter()
        .enumerate()
        .map(|(id, content)| {
            record(
                &id.to_string(),
                &format!(r#""type":"message","message":{{"role":"user","content":{content}}}"#),
            )
        })
        .collect();
    assert_eq!(
        trace(lines.join("\n")).0,
        [
            "0 Message(User)",
            "1 Message(User)",
            "2 Message(User)",
            "3 Message(User)",
            "4 Message(User)"
        ]
    );
}

const NESTED_ID: &str = "aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f";

fn nested_files() -> Vec<rutter::scope::SessionFile> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sessions");
    rutter::scope::list_nested(&Source {
        harness: Harness::Pi,
        location: Location::Root(root),
    })
    .unwrap()
    .into_iter()
    .filter(|file| file.session_id == NESTED_ID)
    .collect()
}

#[test]
fn nested_file_gives_its_entry_under_the_nested_id() {
    let files = nested_files();
    assert_eq!(files.len(), 1);
    let file = &files[0];
    let mut entries = 0;
    Harness::Pi
        .read(&file.path, |row| {
            if let ReaderRow::Entry(entry) = row {
                entries += 1;
                assert_eq!(file.session_id, NESTED_ID);
                assert_eq!(
                    entry,
                    Entry {
                        id: "c1",
                        parent_id: None,
                        timestamp: "2026-01-03T09:00:01.000Z",
                        kind: EntryKind::Message(Role::User),
                    }
                );
            }
        })
        .unwrap();
    assert_eq!(entries, 1);
}

#[test]
fn nested_file_gives_its_marker_block_under_the_nested_id() {
    let files = nested_files();
    assert_eq!(files.len(), 1);
    let file = &files[0];
    let mut blocks = 0;
    Harness::Pi
        .read(&file.path, |row| {
            if let ReaderRow::Block(block) = row {
                blocks += 1;
                assert_eq!(file.session_id, NESTED_ID);
                assert_eq!(
                    block,
                    Block {
                        entry_id: "c1",
                        ordinal: 1,
                        timestamp: "2026-01-03T09:00:01.000Z",
                        kind: Kind::User,
                        text: "markersubagent",
                        tool: None,
                    }
                );
            }
        })
        .unwrap();
    assert_eq!(blocks, 1);
}

#[test]
fn nested_file_gives_a_sessions_row_with_its_own_header_time_and_cwd() {
    let files = nested_files();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].session_id, NESTED_ID);
    let row = session(Harness::Pi.read(&files[0].path, |_| {}).unwrap()).unwrap();
    assert_eq!(
        row,
        SessionRow {
            started: "2026-01-03T09:00:00.000Z".into(),
            cwd: "/Users/me/proj/a".into(),
            name: None,
        }
    );
}

#[test]
fn nested_file_summary_has_the_nested_id_counts_and_last_entry() {
    let files = nested_files();
    assert_eq!(files.len(), 1);
    let file = &files[0];
    assert_eq!(file.session_id, NESTED_ID);
    let mut roles = Vec::new();
    let mut last_entry = None;
    let mut first_user_text = None;
    let result = Harness::Pi
        .read(&file.path, |row| match row {
            ReaderRow::Entry(entry) => {
                roles.push(match entry.kind {
                    EntryKind::Message(role) => Some(role),
                    _ => None,
                });
                last_entry = Some((entry.id.to_owned(), entry.timestamp.to_owned()));
            }
            ReaderRow::Block(block) if block.kind == Kind::User && first_user_text.is_none() => {
                first_user_text = Some(block.text.to_owned());
            }
            ReaderRow::Block(_) => {}
        })
        .unwrap();
    let header = session(result).unwrap();
    assert_eq!(header.started, "2026-01-03T09:00:00.000Z");
    assert_eq!(header.cwd, "/Users/me/proj/a");
    assert_eq!(
        roles
            .iter()
            .filter(|role| **role == Some(Role::User))
            .count(),
        1
    );
    assert_eq!(
        roles
            .iter()
            .filter(|role| **role == Some(Role::Assistant))
            .count(),
        0
    );
    let (id, last_activity) = last_entry.unwrap();
    assert_eq!(id, "c1");
    assert_eq!(last_activity, "2026-01-03T09:00:01.000Z");
    assert_eq!(first_user_text.as_deref(), Some("markersubagent"));
}

#[test]
fn nested_file_is_a_session_apart_from_its_parent_although_its_header_has_its_own_id() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sessions");
    let files = rutter::scope::list_nested(&Source {
        harness: Harness::Pi,
        location: Location::Root(root),
    })
    .unwrap();
    let mut ids: Vec<_> = files
        .iter()
        .filter_map(|file| {
            session(Harness::Pi.read(&file.path, |_| {}).unwrap()).map(|_| file.session_id.as_str())
        })
        .collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "aaaaaaaa-0000-4000-8000-000000000001",
            NESTED_ID,
            "bbbbbbbb-0000-4000-8000-000000000002"
        ]
    );
}
