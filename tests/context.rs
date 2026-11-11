use rutter::block::Kind;
use rutter::context::{ContextBlock, ContextEntry, ContextWindow, Fork};

#[test]
fn context_window_preserves_typed_entries_and_fork_when_cloned() {
    let window = ContextWindow {
        session_id: "session".into(),
        anchor_id: "anchor".into(),
        entries: vec![ContextEntry {
            id: "anchor".into(),
            timestamp: "time".into(),
            blocks: vec![ContextBlock {
                kind: Kind::Assistant,
                text: "Full text\n  École".into(),
            }],
        }],
        fork: Some(Fork {
            entry_id: "anchor".into(),
            children: vec!["child-a".into(), "child-b".into()],
        }),
    };
    let cloned = window.clone();
    assert_eq!(cloned, window);
    assert_eq!(cloned.session_id, "session");
    assert_eq!(cloned.anchor_id, "anchor");
    assert_eq!(cloned.entries[0].id, "anchor");
    assert_eq!(cloned.entries[0].timestamp, "time");
    assert_eq!(cloned.entries[0].blocks[0].kind, Kind::Assistant);
    assert_eq!(cloned.entries[0].blocks[0].text, "Full text\n  École");
    assert_eq!(cloned.fork.as_ref().unwrap().entry_id, "anchor");
    assert_eq!(cloned.fork.unwrap().children, ["child-a", "child-b"]);
    assert!(!format!("{window:?}").is_empty());
}
