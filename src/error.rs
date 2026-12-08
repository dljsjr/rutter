use std::io;
use std::path::PathBuf;

/// An error while rutter reads sessions, renders a document or installs the
/// skill. rutter exits with status 1.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot remove {path}: {source}")]
    Remove {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no session files under {path}")]
    NoSessionFiles { path: PathBuf },
    #[error("session {session_id} not found")]
    SessionNotFound { session_id: String },
    #[error("session {session_id} not found under {path}")]
    SessionNotFoundUnder { session_id: String, path: PathBuf },
    #[error(
        "ambiguous session {session_id}: {} files match: {}. Name the folder of one with --session-dir",
        .paths.len(),
        joined_paths(.paths)
    )]
    AmbiguousSession {
        session_id: String,
        paths: Vec<PathBuf>,
    },
    #[error("entry {entry_id} not found in session {session_id}")]
    EntryNotFound {
        session_id: String,
        entry_id: String,
    },
    #[error("no leaf entry in session {session_id}")]
    NoLeafEntry { session_id: String },
    #[error("{destination} holds other files; give --force to replace them")]
    HoldsOtherFiles { destination: PathBuf },
    #[error("--global needs the home directory, but HOME is not set")]
    HomeNotSet,
    #[error("invalid {option} pattern: {source}")]
    InvalidProjectPattern {
        option: &'static str,
        pattern: PathBuf,
        #[source]
        source: regex::Error,
    },
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Toon(#[from] toon_format::ToonError),
}

/// An error of the command line. rutter exits with status 2.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum UsageError {
    #[error("the argument '{option} <PATH>' cannot be used with '--session-dir <SESSION_DIR>'")]
    ConflictsWithSessionDir { option: &'static str },
    #[error("{option} cannot be used when PI_CODING_AGENT_SESSION_DIR names a session directory")]
    ConflictsWithSessionDirVariable { option: &'static str },
    #[error("invalid {option} kind '{name}'; valid names: {}", .valid.join(", "))]
    InvalidKind {
        option: &'static str,
        name: String,
        valid: Vec<String>,
    },
    #[error("selection must include at least one kind")]
    NoKindSelected,
    #[error("invalid kind: {name}")]
    UnknownKind { name: String },
    #[error("invalid {option} value '{value}'; use YYYY-MM-DD or an RFC 3339 timestamp")]
    InvalidTime { option: &'static str, value: String },
    #[error("{source}")]
    InvalidRegex {
        pattern: String,
        #[source]
        source: regex::Error,
    },
    #[error("{source}")]
    RegexSyntax {
        pattern: String,
        #[source]
        source: Box<regex_syntax::Error>,
    },
    #[error("regex must not match empty text")]
    RegexMatchesEmpty { pattern: String },
    #[error("{source}")]
    InvalidToolPattern {
        pattern: String,
        #[source]
        source: regex::Error,
    },
    #[error("unknown reference '{name}'; valid names: {}", .valid.join(", "))]
    UnknownReference { name: String, valid: Vec<String> },
    #[error("keyword must contain a term")]
    NoKeywordTerm { keyword: String },
    #[error("invalid Boolean query at byte {position}: {reason}")]
    InvalidBoolean {
        position: usize,
        #[source]
        reason: BooleanError,
    },
    #[error("id must not be empty or whitespace")]
    EmptyId { value: String },
    #[error("limit must be at least 1")]
    InvalidLimit { value: String },
    #[error("show requires a session id with --around, or a session and entry id with --at")]
    InvalidShowSelection,
    #[error("show accepts at most {maximum} --at pairs, but got {count}")]
    TooManyShowAnchors { count: usize, maximum: usize },
    #[error("show with --at accepts {option} up to {maximum}, but got {count}")]
    ShowBatchCountTooHigh {
        option: &'static str,
        count: usize,
        maximum: usize,
    },
    #[error("semantic query must not be empty or whitespace")]
    BlankSemanticQuery,
    #[error("search requires --keyword, --keyword-expr, --regex, or --semantic")]
    MissingQuery,
    #[error("the subcommand 'install' cannot be used with '--reference'")]
    InstallWithReference,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BooleanError {
    #[error("expected a term, phrase, NOT, or '('")]
    ExpectedOperand,
    #[error("expected AND or OR between expressions")]
    ExpectedOperator,
    #[error("missing ')' to close '(' at byte {opening}")]
    MissingClose { opening: usize },
    #[error("unexpected ')'")]
    UnexpectedClose,
    #[error("unterminated quoted phrase")]
    UnclosedPhrase,
    #[error("quoted phrase is empty")]
    EmptyPhrase,
    #[error("unsupported quoted escape for {found:?}; use \\\" or \\\\")]
    InvalidEscape { found: char },
    #[error("incomplete escape in quoted phrase")]
    IncompleteEscape,
    #[error("expression exceeds {limit} levels of parentheses and NOT")]
    TooDeep { limit: usize },
    #[error("expression exceeds {limit} tokens")]
    TooManyTokens { limit: usize },
}

fn joined_paths(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}
