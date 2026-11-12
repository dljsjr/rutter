use rutter::harness::Harness;
use std::path::Path;

#[test]
fn tables_dispatches_to_each_harness() {
    assert_eq!(
        Harness::Pi.tables("['file.jsonl']"),
        rutter::harness::pi::tables("['file.jsonl']")
    );
    assert_eq!(
        Harness::ClaudeCode.tables("['file.jsonl']"),
        rutter::harness::claude_code::tables("['file.jsonl']")
    );
}

#[test]
fn claude_code_names_its_active_session_variable() {
    assert_eq!(
        Harness::ClaudeCode.active_variable(),
        "CLAUDE_CODE_SESSION_ID"
    );
}

#[test]
fn pi_names_its_active_session_variable() {
    assert_eq!(Harness::Pi.active_variable(), "SANDPIPER_SESSION_ID");
}

#[test]
fn claude_code_default_root_uses_the_given_home() {
    assert_eq!(
        Harness::ClaudeCode.default_root(Path::new("/home/test")),
        Path::new("/home/test/.claude/projects")
    );
}

#[test]
fn pi_default_root_uses_the_given_home() {
    assert_eq!(
        Harness::Pi.default_root(Path::new("/home/test")),
        Path::new("/home/test/.sandpiper/agent/sessions")
    );
}

#[test]
fn claude_code_session_id_without_underscore_is_the_whole_stem() {
    assert_eq!(Harness::ClaudeCode.session_id("whole-name"), "whole-name");
}

#[test]
fn claude_code_session_id_keeps_underscores() {
    assert_eq!(
        Harness::ClaudeCode.session_id("id_with_more"),
        "id_with_more"
    );
}

#[test]
fn pi_session_id_without_underscore_is_the_whole_stem() {
    assert_eq!(Harness::Pi.session_id("whole-name"), "whole-name");
}

#[test]
fn pi_session_id_is_after_the_first_underscore() {
    assert_eq!(Harness::Pi.session_id("stamp_id_with_more"), "id_with_more");
}

#[test]
fn claude_code_project_folder_replaces_every_non_ascii_alphanumeric_character() {
    assert_eq!(Harness::ClaudeCode.project_dir("/A1.b_c dé"), "-A1-b-c-d-");
}

#[test]
fn claude_code_project_folder_replaces_slashes_and_dashes() {
    assert_eq!(
        Harness::ClaudeCode.project_dir("/Users/me/proj-a"),
        "-Users-me-proj-a"
    );
}

#[test]
fn pi_project_folder_wraps_the_absolute_path() {
    assert_eq!(
        Harness::Pi.project_dir("/Users/me/proj-a"),
        "--Users-me-proj-a--"
    );
}
