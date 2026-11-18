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

#[test]
fn all_kinds_round_trip_in_canonical_order() {
    let names = [
        "user",
        "assistant",
        "thinking",
        "tool_call",
        "tool_result",
        "custom_message",
    ];
    assert_eq!(Kind::ALL.len(), names.len());
    for (kind, name) in Kind::ALL.iter().zip(names) {
        assert_eq!(kind.to_string(), name);
        assert_eq!(name.parse::<Kind>(), Ok(*kind));
    }
    assert!("unknown".parse::<Kind>().is_err());
}

#[test]
fn kind_deserializes_canonical_names_and_rejects_unknown_names() {
    assert_eq!(
        serde_json::from_str::<Kind>(r#""tool_result""#).unwrap(),
        Kind::ToolResult
    );
    let error = serde_json::from_str::<Kind>(r#""unknown""#).unwrap_err();
    assert!(
        error.to_string().starts_with("invalid kind: unknown"),
        "{error}"
    );
}
