use rutter::block::Kind;
use rutter::error::UsageError;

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
    assert_eq!(
        "unknown".parse::<Kind>(),
        Err(UsageError::UnknownKind {
            name: "unknown".into()
        })
    );
}

#[test]
fn kind_deserializes_canonical_names_and_rejects_unknown_names() {
    assert_eq!(
        serde_json::from_str::<Kind>(r#""tool_result""#).unwrap(),
        Kind::ToolResult
    );
    let error = serde_json::from_str::<Kind>(r#""unknown""#).unwrap_err();
    assert!(error.is_data(), "{error:?}");
}

#[test]
fn error_is_an_opt_in_kind_outside_all() {
    assert_eq!(Kind::OPT_IN, [Kind::Error]);
    assert!(!Kind::ALL.contains(&Kind::Error));
    assert_eq!(Kind::Error.to_string(), "error");
    assert_eq!("error".parse::<Kind>(), Ok(Kind::Error));
    assert!(Kind::Error.is_opt_in());
    assert!(Kind::ALL.iter().all(|kind| !kind.is_opt_in()));
}
