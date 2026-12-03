use std::collections::{HashMap, HashSet};

use rutter::block::Kind;
use rutter::harness::{FileRead, Harness, Row, Tool};
use rutter::scope::{Location, Source, discover_nested};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ToolBlock {
    session: String,
    entry: String,
    timestamp: String,
    ordinal: u32,
    call_id: String,
    tool: Option<String>,
    error: Option<bool>,
}

fn assert_tool_fixture_table(harness: Harness, root: &str) {
    let files = discover_nested(&Source {
        harness,
        location: Location::Root(format!("fixtures/tools/{root}").into()),
    })
    .unwrap();
    let mut actual = Vec::new();
    let mut empty_entries = HashSet::new();
    for file in files {
        let mut entries = Vec::new();
        let mut with_blocks = HashSet::new();
        let mut calls = HashMap::new();
        let mut marks = Vec::new();
        let result = harness
            .read(&file.path, |row| match row {
                Row::Entry(entry) => {
                    entries.push((entry.id.to_owned(), entry.timestamp.to_owned()))
                }
                Row::Block(block) => {
                    with_blocks.insert(block.entry_id.to_owned());
                    let (call_id, tool, error) = match (block.kind, block.tool) {
                        (Kind::ToolCall, Some(Tool::Call { id, name })) => {
                            calls.insert(id.to_owned(), name.to_owned());
                            (id, Some(name.to_owned()), None)
                        }
                        (Kind::ToolResult, Some(Tool::Result { call_id, error })) => {
                            (call_id, None, Some(error))
                        }
                        (Kind::ToolCall | Kind::ToolResult, _) | (_, Some(_)) => {
                            panic!("unexpected tool mark: {block:?}")
                        }
                        (_, None) => return,
                    };
                    marks.push(ToolBlock {
                        session: file.session_id.clone(),
                        entry: block.entry_id.to_owned(),
                        timestamp: block.timestamp.to_owned(),
                        ordinal: block.ordinal,
                        call_id: call_id.to_owned(),
                        tool,
                        error,
                    });
                }
            })
            .unwrap();
        assert!(matches!(result, FileRead::Read { session: Some(_) }));
        for (entry, timestamp) in entries {
            if !with_blocks.contains(&entry) {
                empty_entries.insert((file.session_id.clone(), entry, timestamp));
            }
        }
        actual.extend(marks.into_iter().map(|mut mark| {
            if mark.error.is_some() {
                mark.tool = calls.get(&mark.call_id).cloned();
            }
            mark
        }));
    }

    let mut expected = Vec::new();
    for line in include_str!("../fixtures/tools/README.md")
        .lines()
        .filter(|line| line.starts_with("| `"))
    {
        let columns: Vec<_> = line
            .trim_matches('|')
            .split('|')
            .map(|cell| cell.trim().trim_matches('`'))
            .collect();
        let [
            store,
            session,
            entry,
            timestamp,
            ordinal,
            call_id,
            tool,
            error,
        ] = columns[..]
        else {
            panic!("invalid table row: {line}");
        };
        if store != root {
            continue;
        }
        if ordinal == "-" {
            assert!(empty_entries.remove(&(session.into(), entry.into(), timestamp.into())));
            continue;
        }
        expected.push(ToolBlock {
            session: session.into(),
            entry: entry.into(),
            timestamp: timestamp.into(),
            ordinal: ordinal.parse().unwrap(),
            call_id: call_id.into(),
            tool: (tool != "-").then(|| tool.into()),
            error: (error != "-").then(|| error.parse().unwrap()),
        });
    }
    assert!(
        empty_entries.is_empty(),
        "unexpected empty entries: {empty_entries:?}"
    );
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn pi_tool_marks_match_the_fixture_table() {
    assert_tool_fixture_table(Harness::Pi, "pi");
}

#[test]
fn pi_nested_call_marks_match_the_fixture_table() {
    assert_tool_fixture_table(Harness::Pi, "pi-nested");
}

#[test]
fn claude_code_tool_marks_match_the_fixture_table() {
    assert_tool_fixture_table(Harness::ClaudeCode, "claude-code");
}

fn assert_marks(harness: Harness, lines: &str, expected: &[(Kind, &str, Option<Tool<'_>>)]) {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), lines).unwrap();
    let mut expected = expected.iter();
    harness
        .read(file.path(), |row| {
            if let Row::Block(block) = row {
                assert_eq!(Some(&(block.kind, block.text, block.tool)), expected.next());
            }
        })
        .unwrap();
    assert_eq!(expected.next(), None);
}

#[test]
fn pi_error_flag_requires_a_json_boolean_true() {
    for flag in [
        "",
        r#", "isError": null"#,
        r#", "isError": "true""#,
        r#", "isError": 1"#,
    ] {
        let line = format!(
            r#"{{"type":"message","id":"r","timestamp":"t","message":{{"role":"toolResult","toolCallId":"call","content":"error message"{flag}}}}}"#
        );
        assert_marks(
            Harness::Pi,
            &line,
            &[(
                Kind::ToolResult,
                "error message",
                Some(Tool::Result {
                    call_id: "call",
                    error: false,
                }),
            )],
        );
    }
}

#[test]
fn both_harnesses_decode_tool_strings_and_keep_unmarked_text_without_ids() {
    for (harness, lines) in [
        (
            Harness::Pi,
            [
                r#"{"type":"message","id":"a","timestamp":"t","message":{"role":"assistant","content":[{"type":"toolCall","id":"c\u0061ll","name":"b\u0061sh"},{"type":"toolCall","name":"read"}]}}"#,
                r#"{"type":"message","id":"r1","timestamp":"t","message":{"role":"toolResult","toolCallId":"c\u0061ll","content":"failed","isError":true}}"#,
                r#"{"type":"message","id":"r2","timestamp":"t","message":{"role":"toolResult","content":"unknown","isError":true}}"#,
            ],
        ),
        (
            Harness::ClaudeCode,
            [
                r#"{"type":"assistant","uuid":"a","timestamp":"t","message":{"id":"m","content":[{"type":"tool_use","id":"c\u0061ll","name":"b\u0061sh"},{"type":"tool_use","name":"read"}]}}"#,
                r#"{"type":"user","uuid":"r1","timestamp":"t","message":{"content":[{"type":"tool_result","tool_use_id":"c\u0061ll","content":"failed","is_error":true}]}}"#,
                r#"{"type":"user","uuid":"r2","timestamp":"t","message":{"content":[{"type":"tool_result","content":"unknown","is_error":true}]}}"#,
            ],
        ),
    ] {
        assert_marks(
            harness,
            &lines.join("\n"),
            &[
                (
                    Kind::ToolCall,
                    "bash",
                    Some(Tool::Call {
                        id: "call",
                        name: "bash",
                    }),
                ),
                (Kind::ToolCall, "read", None),
                (
                    Kind::ToolResult,
                    "failed",
                    Some(Tool::Result {
                        call_id: "call",
                        error: true,
                    }),
                ),
                (Kind::ToolResult, "unknown", None),
            ],
        );
    }
}

fn assert_script_blocks(is_error: bool, nested_calls: &str, expected: &[(u32, &str, bool)]) {
    let line = format!(
        r#"{{"type":"message","id":"r","timestamp":"t","message":{{"role":"toolResult","toolCallId":"call","toolName":"codemode","content":[{{"type":"text","text":"Script completed"}}],"isError":{is_error}{nested_calls}}}}}"#
    );
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), line).unwrap();
    let mut actual = Vec::new();
    Harness::Pi
        .read(file.path(), |row| {
            if let Row::Block(block) = row {
                assert_eq!((block.entry_id, block.kind), ("r", Kind::ToolResult));
                let Some(Tool::Result {
                    call_id: "call",
                    error,
                }) = block.tool
                else {
                    panic!("unexpected tool mark: {block:?}");
                };
                actual.push((block.ordinal, block.text.to_owned(), error));
            }
        })
        .unwrap();
    let expected: Vec<_> = expected
        .iter()
        .map(|&(ordinal, text, error)| (ordinal, text.to_owned(), error))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn pi_failed_nested_call_without_error_text_marks_the_result_and_adds_no_block() {
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"bash","status":"error"}],"complete":true}"#,
        &[(1, "Script completed", true)],
    );
}

#[test]
fn pi_failed_nested_call_adds_its_error_text_after_the_result_text() {
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"bash","status":"error","arguments":{"command":"ls missing"},"durationMs":3,"error":"ls: missing: No such file\n\n\nCommand exited with code 1"}],"complete":true}"#,
        &[
            (1, "Script completed", true),
            (
                2,
                "ls: missing: No such file\n\n\nCommand exited with code 1",
                true,
            ),
        ],
    );
}

#[test]
fn pi_failed_nested_calls_add_their_error_texts_in_record_order() {
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"edit","status":"error","error":"first failure"},{"id":"call/2","name":"read","status":"ok"},{"id":"call/3","name":"bash","status":"error","error":"second failure"}],"complete":true}"#,
        &[
            (1, "Script completed", true),
            (2, "first failure", true),
            (3, "second failure", true),
        ],
    );
}

#[test]
fn pi_unfinished_nested_call_is_not_a_failure() {
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"read","status":"ok","arguments":{"path":"a.txt"},"durationMs":2},{"id":"call/2","name":"bash","status":"unfinished","arguments":{"command":"sleep 60"}}],"complete":false}"#,
        &[(1, "Script completed", false)],
    );
}

#[test]
fn pi_failed_call_in_details_alone_does_not_mark_the_result() {
    assert_script_blocks(
        false,
        r#","details":{"calls":[{"id":"call/1","name":"bash","args":"{\"command\":\"ls missing\"}","status":"error","durationMs":3}]}"#,
        &[(1, "Script completed", false)],
    );
}

#[test]
fn pi_error_flag_marks_a_script_result_without_a_failed_nested_call() {
    assert_script_blocks(
        true,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"read","status":"ok","arguments":{"path":"a.txt"},"durationMs":2}],"complete":true}"#,
        &[(1, "Script completed", true)],
    );
}

#[test]
fn pi_failed_nested_call_without_arguments_still_marks_the_result() {
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"write","status":"error","argumentsBytes":9000,"durationMs":5,"error":"disk full"}],"complete":true}"#,
        &[(1, "Script completed", true), (2, "disk full", true)],
    );
}

#[test]
fn pi_failed_nested_call_marks_the_result_of_any_tool() {
    let lines = [
        r#"{"type":"message","id":"a","timestamp":"t","message":{"role":"assistant","content":[{"type":"toolCall","id":"call","name":"batch","arguments":{"steps":2}}]}}"#,
        r#"{"type":"message","id":"r","timestamp":"t","message":{"role":"toolResult","toolCallId":"call","toolName":"batch","content":[{"type":"text","text":"2 steps"}],"isError":false,"nestedCalls":{"calls":[{"id":"call/1","name":"read","status":"error","error":"not found"}],"complete":true}}}"#,
    ];
    let result = Some(Tool::Result {
        call_id: "call",
        error: true,
    });
    assert_marks(
        Harness::Pi,
        &lines.join("\n"),
        &[
            (
                Kind::ToolCall,
                r#"batch {"steps":2}"#,
                Some(Tool::Call {
                    id: "call",
                    name: "batch",
                }),
            ),
            (Kind::ToolResult, "2 steps", result),
            (Kind::ToolResult, "not found", result),
        ],
    );
}

#[test]
fn pi_empty_error_text_adds_no_block_and_leaves_no_gap() {
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[{"id":"call/1","name":"bash","status":"error","error":""},{"id":"call/2","name":"bash","status":"error","error":"exit 3"}],"complete":true}"#,
        &[(1, "Script completed", true), (2, "exit 3", true)],
    );
}

#[test]
fn pi_nested_calls_outside_the_contract_give_no_failure() {
    for nested_calls in [
        "null",
        "[]",
        r#"{"calls":"error"}"#,
        r#"{"calls":[null,"error",1]}"#,
        r#"{"calls":[{"status":["error"],"error":"text"}]}"#,
        r#"{"calls":[{"status":"ERROR","error":"text"}]}"#,
    ] {
        assert_script_blocks(
            false,
            &format!(r#","nestedCalls":{nested_calls}"#),
            &[(1, "Script completed", false)],
        );
    }
    assert_script_blocks(
        false,
        r#","nestedCalls":{"calls":[7,{"status":"error","error":42},{"status":"error","error":"text"}]}"#,
        &[(1, "Script completed", true), (2, "text", true)],
    );
}
