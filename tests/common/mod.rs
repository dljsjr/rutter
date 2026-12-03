// Each test crate compiles this module and uses only some of its helpers.
#![allow(dead_code)]

use assert_cmd::Command;

const CALLER_VARIABLES: [&str; 9] = [
    "AI_AGENT",
    "PI_SESSION_ID",
    "PI_SESSION_FILE",
    "PI_CODING_AGENT_DIR",
    "PI_CODING_AGENT_SESSION_DIR",
    "CLAUDE_CODE_SESSION_ID",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "CODEX_HOME",
];

/// The `rutter` binary with the caller's harness, session store and active
/// session removed from its environment. A test opts in to one of them with
/// `.env(name, value)`.
pub fn scrubbed_command() -> Command {
    Command::from_std(scrubbed_std_command())
}

/// The same command as a `std::process::Command`, for tests that spawn it and
/// handle its pipes themselves.
pub fn scrubbed_std_command() -> std::process::Command {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin!("rutter"));
    for variable in CALLER_VARIABLES {
        command.env_remove(variable);
    }
    command
}

/// Runs the command with `--format=json`, requires success with an empty
/// standard error, and returns the parsed document.
pub fn json_document(command: &mut Command) -> serde_json::Value {
    let output = command.arg("--format=json").assert().success().stderr("");
    serde_json::from_slice(&output.get_output().stdout).expect("a JSON document")
}

/// Requires a usage error: exit status 2, nothing on standard output and a
/// message on standard error.
pub fn assert_usage_error(command: &mut Command) {
    let output = command.assert().code(2).stdout("");
    assert!(
        !output.get_output().stderr.is_empty(),
        "a usage error explains itself on standard error"
    );
}

/// Runs the command with `--format=toon`, requires success with an empty
/// standard error, and returns the decoded document.
pub fn toon_document(command: &mut Command) -> serde_json::Value {
    let output = command.arg("--format=toon").assert().success().stderr("");
    let text = std::str::from_utf8(&output.get_output().stdout).expect("UTF-8 TOON");
    toon_format::decode_default(text).expect("a TOON document")
}

/// Requires a runtime error: exit status 1, nothing on standard output and a
/// message on standard error, which it returns.
pub fn assert_runtime_error(command: &mut Command) -> Vec<u8> {
    let output = command.assert().code(1).stdout("");
    let stderr = output.get_output().stderr.clone();
    assert!(!stderr.is_empty(), "a runtime error explains itself");
    stderr
}

/// The path and the kind of reason of a read error.
pub fn read_failure(error: &rutter::error::Error) -> (&std::path::Path, std::io::ErrorKind) {
    match error {
        rutter::error::Error::Read { path, source } => (path, source.kind()),
        other => panic!("not a read error: {other:?}"),
    }
}
