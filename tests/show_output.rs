use rutter::block::Kind;
use rutter::context::{Boundary, ContextBlock, ContextEntry, ContextWindow, Fork};
use rutter::show_output::render;

// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

// insta reads CR LF as LF, and spaces at the end of a line are hard to see, so
// a snapshot about whitespace holds the escaped text.
fn escaped(text: &str) -> String {
    format!("{text:?}")
}

#[test]
fn session_and_anchor_header_has_no_search_summary() {
    let window = ContextWindow {
        session_id: "session-one".into(),
        anchor_id: "anchor-two".into(),
        kinds: Kind::SHOWN.to_vec(),
        entries: vec![],
        fork: None,
    };
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(escaped(&render(&window)));
}

#[test]
fn trailing_newlines_and_blank_lines_are_preserved_without_an_extra_text_line() {
    let window = |text: &str| ContextWindow {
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
    let rendered: Vec<String> = ["text\n", "text\n\n\n", "text\r\n\r\n", "\n"]
        .into_iter()
        .map(|text| escaped(&render(&window(text))))
        .collect();
    insta::assert_snapshot!(rendered.join("\n"));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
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
    insta::assert_snapshot!(marked_end(render(&window)));
}
