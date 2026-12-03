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
fn active_caller_uses_the_variables_of_the_selected_harness() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("active.jsonl");
    std::fs::write(
        &path,
        r#"{"type":"custom","customType":"my-ext/link","data":{"sessionId":"copy"}}"#,
    )
    .unwrap();
    let env = |key: &str| match key {
        "PI_SESSION_ID" => Some("pi-caller".into()),
        "PI_SESSION_FILE" => Some(path.as_os_str().to_owned()),
        "CLAUDE_CODE_SESSION_ID" => Some("claude-caller".into()),
        _ => None,
    };
    let pi = Harness::Pi.active_caller(&env);
    assert_eq!(pi.ids, ["pi-caller"]);
    assert_eq!(pi.file.as_deref(), Some(path.as_path()));
    let claude = Harness::ClaudeCode.active_caller(&env);
    assert_eq!(claude.ids, ["claude-caller"]);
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
fn harness_option_accepts_codex_and_names_it_codex() {
    use clap::Parser;
    let cli =
        rutter::cli::Cli::try_parse_from(["rutter", "--harness", "codex", "sessions"]).unwrap();
    assert_eq!(cli.harness, Some(Harness::Codex));
    assert_eq!(Harness::Codex.to_string(), "codex");
}

#[test]
fn caller_detection_selects_codex_from_ai_agent_or_from_codex_thread_id_without_ai_agent() {
    for (agent, thread, expected) in [
        (Some("codex"), None, Harness::Codex),
        (Some("codex_cli"), None, Harness::Codex),
        (Some("codex"), Some("thread"), Harness::Codex),
        (None, Some("thread"), Harness::Codex),
        (Some(""), Some("thread"), Harness::Codex),
        (None, Some(""), Harness::Pi),
        (Some(""), Some(""), Harness::Pi),
        (Some("pi"), Some("thread"), Harness::Pi),
        (Some("sandpiper"), Some("thread"), Harness::Pi),
        (Some("claude-code"), Some("thread"), Harness::ClaudeCode),
        (Some("unknown"), Some("thread"), Harness::Pi),
        (Some("not-codex"), None, Harness::Pi),
    ] {
        let env = |name: &str| match name {
            "AI_AGENT" => agent.map(Into::into),
            "CODEX_THREAD_ID" => thread.map(Into::into),
            _ => None,
        };
        assert_eq!(Harness::detect(&env), expected, "{agent:?}, {thread:?}");
    }
}

#[test]
fn codex_default_source_is_codex_home_with_tilde_expanded_otherwise_dot_codex() {
    use rutter::scope::Location;
    for (codex_home, expected) in [
        (None, "/home/test/.codex"),
        (Some(""), "/home/test/.codex"),
        (Some("/custom/codex"), "/custom/codex"),
        (Some("~"), "/home/test"),
        (Some("~/codex-home"), "/home/test/codex-home"),
        (Some("~me/codex"), "~me/codex"),
        (Some("relative/codex"), "relative/codex"),
    ] {
        let env = |name: &str| match name {
            "HOME" => Some("/home/test".into()),
            "CODEX_HOME" => codex_home.map(Into::into),
            _ => None,
        };
        assert_eq!(
            Harness::Codex.default_location(&env),
            Location::Root(expected.into()),
            "{codex_home:?}"
        );
    }
}

#[test]
fn codex_starts_sessions_only_with_a_session_meta_line() {
    for (line, expected) in [
        (
            r#"{"timestamp":"t","ordinal":0,"type":"session_meta","payload":{"id":"one","cwd":"/w"}}"#,
            true,
        ),
        (
            r#"{"timestamp":"t","type":"session_meta","payload":{"id":"one"}}"#,
            true,
        ),
        (r#"{"type":"session_meta"}"#, false),
        (
            r#"{"type":"response_item","payload":{"type":"message"}}"#,
            false,
        ),
        (r#"{"type":"session_meta","payload":"text"}"#, false),
        (r#"{"type":"session"}"#, false),
        (r#"{"sessionId":"one"}"#, false),
        (r#"[{"type":"session_meta"}]"#, false),
        ("null", false),
        ("{invalid", false),
        ("", false),
    ] {
        assert_eq!(Harness::Codex.starts_session(line), expected, "{line:?}");
    }
}

#[test]
fn codex_active_caller_is_the_thread_or_for_a_sub_agent_the_root_and_the_thread() {
    for (thread, session, expected) in [
        (Some("thread"), Some("thread"), vec!["thread"]),
        (Some("thread"), None, vec!["thread"]),
        (Some("thread"), Some(""), vec!["thread"]),
        (Some("thread"), Some("root"), vec!["root/thread"]),
        (Some(""), Some("root"), vec![]),
        (None, Some("root"), vec![]),
        (None, None, vec![]),
    ] {
        let env = |name: &str| match name {
            "CODEX_THREAD_ID" => thread.map(Into::into),
            "CODEX_SESSION_ID" => session.map(Into::into),
            "PI_SESSION_ID" => Some("pi".into()),
            "PI_SESSION_FILE" => Some("/pi/file.jsonl".into()),
            "CLAUDE_CODE_SESSION_ID" => Some("claude".into()),
            _ => None,
        };
        let caller = Harness::Codex.active_caller(&env);
        assert_eq!(caller.ids, expected, "{thread:?}, {session:?}");
        assert_eq!(caller.file, None);
    }
}

#[test]
fn codex_session_id_is_the_file_stem_after_the_rollout_time() {
    for (stem, expected) in [
        (
            "rollout-2026-12-02T18-14-35-01a00000-0000-7000-8000-000000000001",
            "01a00000-0000-7000-8000-000000000001",
        ),
        (
            "rollout-2026-12-02T18-25-39-01a00000-0000-7000-8000-000000000001_01a00000-0000-7000-8000-000000000002",
            "01a00000-0000-7000-8000-000000000001_01a00000-0000-7000-8000-000000000002",
        ),
        ("rollout-harbor", "harbor"),
    ] {
        assert_eq!(Harness::Codex.session_id(stem), expected, "{stem}");
    }
}
