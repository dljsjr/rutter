use rutter::block::{Kind, TextBlock};

#[test]
fn text_blocks_expose_metadata_and_print_lowercase_kinds() {
    let block = TextBlock {
        session_id: "session".into(),
        entry_id: "entry".into(),
        timestamp: "time".into(),
        kind: Kind::User,
        text: "text".into(),
    };
    assert_eq!(block.kind.to_string(), "user");
    assert_eq!(Kind::Assistant.to_string(), "assistant");
    assert_eq!(
        (
            block.session_id,
            block.entry_id,
            block.timestamp,
            block.text
        ),
        (
            "session".into(),
            "entry".into(),
            "time".into(),
            "text".into()
        )
    );
}
