use std::io;
use std::path::PathBuf;

use rutter::error::{BooleanError, Error, UsageError};

fn reason() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Permission denied (os error 13)",
    )
}

fn regex_error(pattern: &str) -> regex::Error {
    regex::Regex::new(pattern).unwrap_err()
}

fn size_error() -> regex::Error {
    regex::RegexBuilder::new("a{100}")
        .size_limit(10)
        .build()
        .unwrap_err()
}

/// The variant's name. The match is exhaustive, so a new variant fails to
/// compile until this test shows its message.
fn runtime_name(error: &Error) -> &'static str {
    match error {
        Error::Read { .. } => "Read",
        Error::Write { .. } => "Write",
        Error::Remove { .. } => "Remove",
        Error::NoSessionFiles { .. } => "NoSessionFiles",
        Error::SessionNotFound { .. } => "SessionNotFound",
        Error::SessionNotFoundUnder { .. } => "SessionNotFoundUnder",
        Error::AmbiguousSession { .. } => "AmbiguousSession",
        Error::EntryNotFound { .. } => "EntryNotFound",
        Error::NoLeafEntry { .. } => "NoLeafEntry",
        Error::HoldsOtherFiles { .. } => "HoldsOtherFiles",
        Error::HomeNotSet => "HomeNotSet",
        Error::InvalidProjectPattern { .. } => "InvalidProjectPattern",
        Error::Json(_) => "Json",
        Error::Toon(_) => "Toon",
    }
}

fn usage_name(error: &UsageError) -> &'static str {
    match error {
        UsageError::ConflictsWithSessionDir { .. } => "ConflictsWithSessionDir",
        UsageError::ConflictsWithSessionDirVariable { .. } => "ConflictsWithSessionDirVariable",
        UsageError::InvalidKind { .. } => "InvalidKind",
        UsageError::NoKindSelected => "NoKindSelected",
        UsageError::UnknownKind { .. } => "UnknownKind",
        UsageError::InvalidTime { .. } => "InvalidTime",
        UsageError::InvalidRegex { .. } => "InvalidRegex",
        UsageError::RegexSyntax { .. } => "RegexSyntax",
        UsageError::RegexMatchesEmpty { .. } => "RegexMatchesEmpty",
        UsageError::InvalidToolPattern { .. } => "InvalidToolPattern",
        UsageError::UnknownReference { .. } => "UnknownReference",
        UsageError::NoKeywordTerm { .. } => "NoKeywordTerm",
        UsageError::InvalidBoolean { .. } => "InvalidBoolean",
        UsageError::EmptyId { .. } => "EmptyId",
        UsageError::InvalidLimit { .. } => "InvalidLimit",
        UsageError::InvalidShowSelection => "InvalidShowSelection",
        UsageError::TooManyShowAnchors { .. } => "TooManyShowAnchors",
        UsageError::ShowBatchCountTooHigh { .. } => "ShowBatchCountTooHigh",
        UsageError::BlankSemanticQuery => "BlankSemanticQuery",
        UsageError::MissingQuery => "MissingQuery",
        UsageError::InstallWithReference => "InstallWithReference",
    }
}

#[test]
fn each_error_variant_keeps_its_message() {
    let runtime = [
        Error::Read {
            path: PathBuf::from("/store/project/s1.jsonl"),
            source: reason(),
        },
        Error::Write {
            path: PathBuf::from("/work/.agents/skills/rutter/SKILL.md"),
            source: reason(),
        },
        Error::Remove {
            path: PathBuf::from("/work/.agents/skills/rutter"),
            source: reason(),
        },
        Error::NoSessionFiles {
            path: PathBuf::from("/store"),
        },
        Error::SessionNotFound {
            session_id: "s9".into(),
        },
        Error::SessionNotFoundUnder {
            session_id: "s9".into(),
            path: PathBuf::from("/store"),
        },
        Error::AmbiguousSession {
            session_id: "s1".into(),
            paths: vec![
                PathBuf::from("/store/a/s1.jsonl"),
                PathBuf::from("/store/b/s1.jsonl"),
            ],
        },
        Error::EntryNotFound {
            session_id: "s1".into(),
            entry_id: "e9".into(),
        },
        Error::NoLeafEntry {
            session_id: "s1".into(),
        },
        Error::HoldsOtherFiles {
            destination: PathBuf::from("/work/.agents/skills/rutter"),
        },
        Error::HomeNotSet,
        Error::InvalidProjectPattern {
            option: "--exclude-project",
            pattern: PathBuf::from("/work/*"),
            source: size_error(),
        },
        Error::Json(serde_json::from_str::<u8>("x").unwrap_err()),
        Error::Toon(toon_format::ToonError::SerializationError("example".into())),
    ];
    let usage = [
        UsageError::ConflictsWithSessionDir {
            option: "--project",
        },
        UsageError::ConflictsWithSessionDirVariable {
            option: "--exclude-project",
        },
        UsageError::InvalidKind {
            option: "--kinds",
            name: "nonsense".into(),
            valid: vec!["user".into(), "error".into(), "all".into()],
        },
        UsageError::NoKindSelected,
        UsageError::UnknownKind {
            name: "nonsense".into(),
        },
        UsageError::InvalidTime {
            option: "--since",
            value: "7d".into(),
        },
        UsageError::InvalidRegex {
            pattern: "(".into(),
            source: regex_error("("),
        },
        UsageError::RegexSyntax {
            pattern: "(".into(),
            source: Box::new(regex_syntax::Parser::new().parse("(").unwrap_err()),
        },
        UsageError::RegexMatchesEmpty {
            pattern: "x*".into(),
        },
        UsageError::InvalidToolPattern {
            pattern: "read*".into(),
            source: size_error(),
        },
        UsageError::UnknownReference {
            name: "nowhere".into(),
            valid: vec!["claude-code".into(), "codex".into(), "pi".into()],
        },
        UsageError::NoKeywordTerm {
            keyword: " ".into(),
        },
        UsageError::EmptyId { value: " ".into() },
        UsageError::InvalidLimit { value: "0".into() },
        UsageError::InvalidShowSelection,
        UsageError::TooManyShowAnchors {
            count: 17,
            maximum: 16,
        },
        UsageError::ShowBatchCountTooHigh {
            option: "--before",
            count: 21,
            maximum: 20,
        },
        UsageError::BlankSemanticQuery,
        UsageError::MissingQuery,
        UsageError::InstallWithReference,
    ];
    let mut messages = String::new();
    for error in &runtime {
        messages.push_str(&format!("Error::{}: {error}\n", runtime_name(error)));
    }
    for error in &usage {
        messages.push_str(&format!("UsageError::{}: {error}\n", usage_name(error)));
    }
    insta::assert_snapshot!(messages);
}

#[test]
fn each_boolean_error_keeps_its_message() {
    let reasons = [
        BooleanError::ExpectedOperand,
        BooleanError::ExpectedOperator,
        BooleanError::MissingClose { opening: 3 },
        BooleanError::UnexpectedClose,
        BooleanError::UnclosedPhrase,
        BooleanError::EmptyPhrase,
        BooleanError::InvalidEscape { found: 'x' },
        BooleanError::IncompleteEscape,
        BooleanError::TooDeep { limit: 32 },
        BooleanError::TooManyTokens { limit: 256 },
    ];
    let mut messages = String::new();
    for reason in reasons {
        let name = format!("{reason:?}");
        let error = UsageError::InvalidBoolean {
            position: 10,
            reason,
        };
        messages.push_str(&format!("{} {name}: {error}\n", usage_name(&error)));
    }
    insta::assert_snapshot!(messages);
}
