use rutter::harness::{FileRead, Harness};

#[test]
fn reader_reports_a_vanished_file_without_visiting_rows() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("vanished.jsonl");
    std::fs::write(&path, "").unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        Harness::Pi
            .read(&path, |_| panic!("unexpected row"))
            .unwrap(),
        FileRead::Missing
    );
}

#[test]
fn reader_reports_a_read_error_with_the_path_and_reason() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path();
    let reason = std::fs::read(path).unwrap_err();
    let error = Harness::Pi
        .read(path, |_| panic!("unexpected row"))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("cannot read {}: {reason}", path.display())
    );
}

#[cfg(unix)]
#[test]
fn reader_reports_an_open_error_other_than_not_found() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let path = file.path().join("not-a-directory.jsonl");
    let reason = std::fs::File::open(&path).unwrap_err();
    let error = Harness::Pi
        .read(&path, |_| panic!("unexpected row"))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("cannot read {}: {reason}", path.display())
    );
}

#[test]
fn pi_starts_sessions_only_with_a_session_header() {
    for (line, expected) in [
        (r#"{"type":"session","id":"one"}"#, true),
        (r#"{"type":"message"}"#, false),
        (r#"{"sessionId":"one"}"#, false),
        (r#"{"type":null}"#, false),
        (r#"[{"type":"session"}]"#, false),
        ("null", false),
        ("{invalid", false),
        ("", false),
    ] {
        assert_eq!(Harness::Pi.starts_session(line), expected, "{line:?}");
    }
}

#[test]
fn claude_code_starts_sessions_only_with_a_session_id_key() {
    for (line, expected) in [
        (r#"{"sessionId":"one","type":"user"}"#, true),
        (r#"{"sessionId":null}"#, true),
        (r#"{"type":"session"}"#, false),
        (r#"{"type":"started"}"#, false),
        (r#"[{"sessionId":"one"}]"#, false),
        ("null", false),
        ("{invalid", false),
        ("", false),
    ] {
        assert_eq!(
            Harness::ClaudeCode.starts_session(line),
            expected,
            "{line:?}"
        );
    }
}

#[test]
fn active_caller_uses_the_selected_harness_and_its_linked_sessions() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("active.jsonl");
    std::fs::write(
        &path,
        r#"{"type":"custom","customType":"pccp/cc-session","data":{"ccSessionId":"copy"}}
{"type":"custom","customType":"pccp/cc-session","data":{"ccSessionId":""}}
"#,
    )
    .unwrap();
    let env = |key: &str| match key {
        "PI_SESSION_ID" => Some("pi-caller".into()),
        "PI_SESSION_FILE" => Some(path.as_os_str().to_owned()),
        "CLAUDE_CODE_SESSION_ID" => Some("claude-caller".into()),
        _ => None,
    };
    let pi = Harness::Pi.active_caller(&env).unwrap();
    assert_eq!(pi.ids, ["pi-caller"]);
    assert_eq!(pi.file.as_deref(), Some(path.as_path()));
    let claude = Harness::ClaudeCode.active_caller(&env).unwrap();
    assert_eq!(claude.ids, ["claude-caller", "copy"]);
    assert_eq!(claude.file, None);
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

#[test]
fn project_folder_patterns_keep_wildcards_and_apply_each_harness_rule() {
    let path = r"//A1.b_c dé\work:proj-*?/x";
    assert_eq!(
        Harness::Pi.project_dir_pattern(path),
        "---A1.b_c dé-work-proj-*?-x--"
    );
    assert_eq!(
        Harness::ClaudeCode.project_dir_pattern(path),
        "--A1-b-c-d--work-proj-*?-x"
    );
    assert_eq!(Harness::ClaudeCode.project_dir("/p*?"), "-p--");
}

#[test]
fn caller_detection_follows_ai_agent() {
    for (value, expected) in [
        (Some("pi"), Harness::Pi),
        (Some("sandpiper"), Harness::Pi),
        (Some("claude-code"), Harness::ClaudeCode),
        (Some("claude-code_2-1-322_agent"), Harness::ClaudeCode),
        (Some(""), Harness::Pi),
        (Some("unknown"), Harness::Pi),
        (Some("my-claude-wrapper"), Harness::Pi),
        (Some("not-claude-code"), Harness::Pi),
        (None, Harness::Pi),
    ] {
        let env = |name: &str| match name {
            "AI_AGENT" => value.map(Into::into),
            _ => None,
        };
        assert_eq!(Harness::detect(&env), expected, "{value:?}");
    }
}

#[test]
fn linked_sessions_reads_ids_in_order() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("active.jsonl");
    std::fs::write(
        &path,
        r#"{"type":"custom","customType":"pccp/cc-session","data":{"ccSessionId":"one"}}
{"type":"custom","customType":"pccp/cc-session","data":{"ccSessionId":"two"}}
"#,
    )
    .unwrap();
    assert_eq!(
        rutter::harness::pi::linked_claude_code_sessions(&path).unwrap(),
        ["one", "two"]
    );
}

#[test]
fn linked_sessions_deduplicates_ids_at_first_appearance() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("active.jsonl");
    let lines: Vec<_> = ["one", "two", "one", "three", "two"].into_iter().map(|id| format!(r#"{{"type":"custom","customType":"pccp/cc-session","data":{{"ccSessionId":"{id}"}}}}"#)).collect();
    std::fs::write(&path, lines.join("\n")).unwrap();
    assert_eq!(
        rutter::harness::pi::linked_claude_code_sessions(&path).unwrap(),
        ["one", "two", "three"]
    );
}

#[test]
fn linked_sessions_ignores_unrelated_entries_and_malformed_lines() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("active.jsonl");
    std::fs::write(&path, concat!(
        "{not json}\n",
        "{\"type\":\"custom\",\"customType\":\"other\",\"data\":{\"ccSessionId\":\"wrong\"}}\n",
        "{\"type\":\"custom_message\",\"customType\":\"pccp/cc-session\",\"data\":{\"ccSessionId\":\"wrong\"}}\n",
        "{\"type\":\"custom\",\"customType\":\"pccp/cc-session\",\"data\":{\"ccSessionId\":\"right\",\"model\":\"m\"}}\n"
    )).unwrap();
    assert_eq!(
        rutter::harness::pi::linked_claude_code_sessions(&path).unwrap(),
        ["right"]
    );
}

#[test]
fn linked_sessions_skips_non_utf8_lines_and_keeps_links_before_and_after_them() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), b"{\"type\":\"custom\",\"customType\":\"pccp/cc-session\",\"data\":{\"ccSessionId\":\"one\"}}\n\xff\n{\"type\":\"custom\",\"customType\":\"pccp/cc-session\",\"data\":{\"ccSessionId\":\"bad\"},\"extra\":\"\xff\"}\n{\"type\":\"custom\",\"customType\":\"pccp/cc-session\",\"data\":{\"ccSessionId\":\"two\"}}\n\xc3").unwrap();
    assert_eq!(
        rutter::harness::pi::linked_claude_code_sessions(file.path()).unwrap(),
        ["one", "two"]
    );
}

#[test]
fn linked_sessions_accepts_an_empty_file() {
    let file = tempfile::NamedTempFile::new().unwrap();
    assert!(
        rutter::harness::pi::linked_claude_code_sessions(file.path())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn linked_sessions_reports_a_missing_file() {
    let directory = tempfile::tempdir().unwrap();
    assert!(
        rutter::harness::pi::linked_claude_code_sessions(&directory.path().join("missing"))
            .is_err()
    );
}
