use rutter::block::Kind;
use rutter::context::{Boundary, ContextBlock, ContextEntry, ContextWindow, Fork};
use rutter::show_output::render;

#[test]
fn session_and_anchor_header_has_no_search_summary() {
    let window = ContextWindow {
        session_id: "session-one".into(),
        anchor_id: "anchor-two".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![],
        fork: None,
    };
    assert_eq!(
        render(&window),
        "Session session-one around entry anchor-two\n"
    );
}

#[test]
fn narrowed_selection_names_selected_kinds_on_the_second_line() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: vec![Kind::User, Kind::Assistant],
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "time".into(),
            boundary: None,
            blocks: vec![ContextBlock {
                kind: Kind::Assistant,
                text: "Answer.".into(),
            }],
        }],
        fork: None,
    };
    assert_eq!(
        render(&window),
        concat!(
            "Session s around entry anchor\n",
            "Kinds: user, assistant.\n",
            "> time  entry anchor\n",
            "    assistant\n",
            "    Answer.\n\n",
        ),
    );
}

#[test]
fn empty_anchor_has_marker_placeholder_and_final_blank_line() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "2026-01-01T09:00:02.000Z".into(),
            boundary: None,
            blocks: vec![],
        }],
        fork: None,
    };
    assert_eq!(
        render(&window),
        "Session s around entry anchor\n> 2026-01-01T09:00:02.000Z  entry anchor\n    [No conversation text.]\n\n"
    );
}

#[test]
fn anchor_block_renders_kind_and_text_without_placeholder() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "time".into(),
            boundary: None,
            blocks: vec![ContextBlock {
                kind: Kind::Assistant,
                text: "It follows parent links.".into(),
            }],
        }],
        fork: None,
    };
    assert_eq!(
        render(&window),
        "Session s around entry anchor\n> time  entry anchor\n    assistant\n    It follows parent links.\n\n"
    );
}

#[test]
fn entries_keep_window_order_and_only_anchor_has_marker() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![
            ContextEntry {
                id: "z-before".into(),
                timestamp: "2026-01-03".into(),
                boundary: None,
                blocks: vec![ContextBlock {
                    kind: Kind::User,
                    text: "Before.".into(),
                }],
            },
            ContextEntry {
                id: "anchor".into(),
                timestamp: "2026-01-02".into(),
                boundary: None,
                blocks: vec![ContextBlock {
                    kind: Kind::Assistant,
                    text: "Anchor.".into(),
                }],
            },
            ContextEntry {
                id: "a-after".into(),
                timestamp: "2026-01-01".into(),
                boundary: None,
                blocks: vec![ContextBlock {
                    kind: Kind::User,
                    text: "After.".into(),
                }],
            },
        ],
        fork: None,
    };
    assert_eq!(
        render(&window),
        "Session s around entry anchor\n  2026-01-03  entry z-before\n    user\n    Before.\n\n> 2026-01-02  entry anchor\n    assistant\n    Anchor.\n\n  2026-01-01  entry a-after\n    user\n    After.\n\n"
    );
}

#[test]
fn multiline_text_keeps_unicode_blank_lines_and_original_whitespace() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "time".into(),
            boundary: None,
            blocks: vec![ContextBlock {
                kind: Kind::User,
                text: "\n  École\t🦊\n\n    last  ".into(),
            }],
        }],
        fork: None,
    };
    assert_eq!(
        render(&window),
        "Session s around entry anchor\n> time  entry anchor\n    user\n    \n      École\t🦊\n    \n        last  \n\n"
    );
}

#[test]
fn trailing_newlines_and_blank_lines_are_preserved_without_an_extra_text_line() {
    for (text, indented) in [
        ("text\n", "    text\n"),
        ("text\n\n\n", "    text\n    \n    \n"),
        ("text\r\n\r\n", "    text\r\n    \r\n"),
        ("\n", "    \n"),
    ] {
        let window = ContextWindow {
            session_id: "s".into(),
            anchor_id: "anchor".into(),
            kinds: Kind::SHOWN.to_vec(),
            entries: vec![ContextEntry {
                id: "anchor".into(),
                timestamp: "time".into(),
                boundary: None,
                blocks: vec![ContextBlock {
                    kind: Kind::User,
                    text: text.into(),
                }],
            }],
            fork: None,
        };
        assert_eq!(
            render(&window),
            format!("Session s around entry anchor\n> time  entry anchor\n    user\n{indented}\n"),
            "text: {text:?}"
        );
    }
}

#[test]
fn fork_notice_follows_final_entry_with_continuation_ids() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![
            ContextEntry {
                id: "anchor".into(),
                timestamp: "one".into(),
                boundary: None,
                blocks: vec![],
            },
            ContextEntry {
                id: "fork-point".into(),
                timestamp: "two".into(),
                boundary: None,
                blocks: vec![ContextBlock {
                    kind: Kind::Assistant,
                    text: "Choose a branch.".into(),
                }],
            },
        ],
        fork: Some(Fork {
            entry_id: "fork-point".into(),
            children: vec!["child-a".into(), "child-b".into(), "child-c".into()],
        }),
    };
    assert_eq!(
        render(&window),
        "Session s around entry anchor\n> one  entry anchor\n    [No conversation text.]\n\n  two  entry fork-point\n    assistant\n    Choose a branch.\n\nStopped at fork fork-point. Continuations: child-a, child-b, child-c.\n"
    );
}

#[test]
fn all_block_kinds_and_repeated_kinds_keep_original_order_in_one_entry() {
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "time".into(),
            boundary: None,
            blocks: vec![
                ContextBlock {
                    kind: Kind::Thinking,
                    text: "Consider links.\n".into(),
                },
                ContextBlock {
                    kind: Kind::Assistant,
                    text: "First answer.".into(),
                },
                ContextBlock {
                    kind: Kind::ToolCall,
                    text: "read {\"path\":\"notes.txt\"}".into(),
                },
                ContextBlock {
                    kind: Kind::ToolResult,
                    text: "Read result.".into(),
                },
                ContextBlock {
                    kind: Kind::CustomMessage,
                    text: "A notification.".into(),
                },
                ContextBlock {
                    kind: Kind::User,
                    text: "Continue.".into(),
                },
                ContextBlock {
                    kind: Kind::Assistant,
                    text: "Second answer.".into(),
                },
            ],
        }],
        fork: None,
    };
    assert_eq!(
        render(&window),
        "Session s around entry anchor\n> time  entry anchor\n    thinking\n    Consider links.\n    assistant\n    First answer.\n    tool_call\n    read {\"path\":\"notes.txt\"}\n    tool_result\n    Read result.\n    custom_message\n    A notification.\n    user\n    Continue.\n    assistant\n    Second answer.\n\n"
    );
}

#[test]
fn text_longer_than_a_search_snippet_is_rendered_in_full() {
    let text = "A quiet path follows the coast above the water.  Every morning the keeper walks past the wooden gate and checks the weather. Seabirds circle the rocks while the tide covers the sand. The village wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward through the old stone tower. From the top, the keeper can see green fields beyond the cliffs and distant sails on the horizon. By evening the lamps in the village reflect on the calm water, and the path is empty again. École 🦊.";
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "anchor".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "time".into(),
            boundary: None,
            blocks: vec![ContextBlock {
                kind: Kind::Assistant,
                text: text.into(),
            }],
        }],
        fork: None,
    };
    assert_eq!(
        render(&window),
        format!(
            "Session s around entry anchor\n> time  entry anchor\n    assistant\n    {text}\n\n"
        )
    );
}

#[test]
fn boundaries_print_their_mark_in_place_of_blocks() {
    let entry = |id: &str, boundary| ContextEntry {
        id: id.into(),
        timestamp: "time".into(),
        boundary: Some(boundary),
        blocks: vec![],
    };
    let window = ContextWindow {
        session_id: "s".into(),
        anchor_id: "none".into(),
        kinds: vec![Kind::User],
        entries: vec![
            entry(
                "kept",
                Boundary::Compaction {
                    first_kept: Some("a1".into()),
                },
            ),
            entry("branch", Boundary::BranchSummary),
            entry("none", Boundary::Compaction { first_kept: None }),
        ],
        fork: None,
    };
    assert_eq!(
        render(&window),
        concat!(
            "Session s around entry none\n",
            "Kinds: user.\n",
            "  time  entry kept\n",
            "    [Compaction: from here the model sees a summary in place of the entries before entry a1.]\n\n",
            "  time  entry branch\n",
            "    [Branch summary: from here the model sees a summary of another branch.]\n\n",
            "> time  entry none\n",
            "    [Compaction: from here the model sees a summary in place of all earlier entries.]\n\n",
        )
    );
}
