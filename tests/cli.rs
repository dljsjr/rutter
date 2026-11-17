use assert_cmd::Command;
use predicates::prelude::*;
use rutter::harness::Harness;

#[test]
fn format_defaults_to_text() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from(["rutter", "sessions"]).unwrap();
    assert_eq!(cli.format, rutter::format::Format::Text);
}

#[test]
fn format_accepts_all_values_before_and_after_each_command() {
    use clap::Parser;
    use rutter::format::Format;
    for (name, format) in [
        ("text", Format::Text),
        ("json", Format::Json),
        ("toon", Format::Toon),
    ] {
        for args in [
            vec!["sessions"],
            vec!["search", "--keyword", "harbor"],
            vec!["show", "session", "--around", "entry"],
        ] {
            let mut before = vec!["rutter", "--format", name];
            before.extend(&args);
            let mut after = vec!["rutter"];
            after.extend(&args);
            after.extend(["--format", name]);
            for arguments in [before, after] {
                assert_eq!(
                    rutter::cli::Cli::try_parse_from(arguments).unwrap().format,
                    format
                );
            }
        }
    }
}

#[test]
fn explicit_text_matches_default_output_for_every_command() {
    for args in [
        vec!["sessions"],
        vec!["search", "--keyword", "harbor"],
        vec![
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a5",
        ],
    ] {
        let run = |explicit| {
            let mut command = clean_command();
            command.args(["--root", "fixtures/sessions"]).args(&args);
            if explicit {
                command.args(["--format", "text"]);
            }
            command.output().unwrap()
        };
        let default = run(false);
        let text = run(true);
        assert!(default.status.success());
        assert_eq!(text.status, default.status);
        assert_eq!(text.stdout, default.stdout);
        assert_eq!(text.stderr, default.stderr);
    }
}

#[test]
fn invalid_format_is_a_usage_error_without_stdout() {
    clean_command()
        .args(["--root", "fixtures/sessions", "sessions", "--format", "xml"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            predicate::str::contains("invalid value 'xml'")
                .and(predicate::str::contains("text, json, toon")),
        );
}

#[test]
fn pi_binary_uses_home_for_the_default_root() {
    let home = tempfile::tempdir().unwrap();
    clean_command()
        .env("HOME", home.path())
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .arg("sessions")
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "no session files under {}\n",
            home.path().join(".pi/agent/sessions").display()
        ));
}

#[test]
fn pi_binary_uses_sandpiper_root_only_for_the_sandpiper_caller() {
    let home = tempfile::tempdir().unwrap();
    for (agent, directory) in [
        ("sandpiper", ".sandpiper"),
        ("sandpiper_test", ".pi"),
        ("pi", ".pi"),
        ("claude-code_test", ".pi"),
    ] {
        clean_command()
            .env("HOME", home.path())
            .env("AI_AGENT", agent)
            .args(["--harness", "pi", "sessions"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!(
                "no session files under {}\n",
                home.path().join(directory).join("agent/sessions").display()
            ));
    }
}

#[test]
fn pi_binary_uses_the_agent_directory_before_the_caller_default() {
    let home = tempfile::tempdir().unwrap();
    let agent = home.path().join("custom-agent");
    clean_command()
        .env("HOME", home.path())
        .env("AI_AGENT", "sandpiper")
        .env("PI_CODING_AGENT_DIR", &agent)
        .args(["--harness", "pi", "sessions"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "no session files under {}\n",
            agent.join("sessions").display()
        ));
}

#[test]
fn explicit_pi_matches_the_default_harness_for_every_command() {
    for args in [
        vec!["sessions"],
        vec!["search", "--keyword", "harbor"],
        vec![
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a5",
        ],
    ] {
        let run = |explicit| {
            let mut command = crate::clean_command();
            command
                .env_remove("PI_SESSION_ID")
                .env_remove("PI_SESSION_FILE")
                .env_remove("CLAUDE_CODE_SESSION_ID")
                .args(["--root", "fixtures/sessions"]);
            if explicit {
                command.args(["--harness", "pi"]);
            }
            command.args(&args).output().unwrap()
        };
        let default = run(false);
        let explicit = run(true);
        assert!(default.status.success());
        assert_eq!(explicit.status, default.status);
        assert_eq!(explicit.stdout, default.stdout);
        assert_eq!(explicit.stderr, default.stderr);
    }
}

#[test]
fn scope_uses_the_selected_harness_project_rule() {
    let scope = rutter::cli::scope(
        Harness::ClaudeCode,
        Some(std::path::Path::new("./a/../b")),
        None,
        false,
        false,
        vec![],
        std::path::Path::new("/work"),
    );
    let rutter::scope::Target::Project(project) = scope.target else {
        panic!("expected project")
    };
    assert_eq!(project.path, std::path::Path::new("/work/b"));
    assert_eq!(project.dir_name, "-work-b");
}

#[test]
fn explicit_session_directory_overrides_each_harness_default() {
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        let source = rutter::cli::source(
            harness,
            None,
            Some("override".into()),
            std::path::Path::new("/home/test"),
            Default::default(),
        );
        assert_eq!(source.harness, harness);
        assert_eq!(
            source.location,
            rutter::scope::Location::SessionDir("override".into())
        );
    }
}

#[test]
fn explicit_root_overrides_each_harness_default() {
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        let source = rutter::cli::source(
            harness,
            Some("override".into()),
            None,
            std::path::Path::new("/home/test"),
            Default::default(),
        );
        assert_eq!(source.harness, harness);
        assert_eq!(
            source.location,
            rutter::scope::Location::Root("override".into())
        );
    }
}

#[test]
fn source_uses_each_harness_default_root_from_the_given_home() {
    use std::path::Path;
    for (harness, root) in [
        (Harness::Pi, "/home/test/.pi/agent/sessions"),
        (Harness::ClaudeCode, "/home/test/.claude/projects"),
    ] {
        let source = rutter::cli::source(
            harness,
            None,
            None,
            Path::new("/home/test"),
            Default::default(),
        );
        assert_eq!(source.harness, harness);
        assert_eq!(source.location, rutter::scope::Location::Root(root.into()));
    }
}

#[test]
fn source_uses_sandpiper_root_only_for_the_sandpiper_caller() {
    use std::path::Path;
    for (agent, directory) in [
        (Some("sandpiper"), ".sandpiper"),
        (Some("sandpiper_test"), ".pi"),
        (Some("pi"), ".pi"),
        (Some("claude-code_test"), ".pi"),
        (Some(""), ".pi"),
        (None, ".pi"),
    ] {
        let source = rutter::cli::source(
            Harness::Pi,
            None,
            None,
            Path::new("/home/test"),
            rutter::cli::SourceDefaults {
                ai_agent: agent,
                ..Default::default()
            },
        );
        assert_eq!(
            source.location,
            rutter::scope::Location::Root(
                Path::new("/home/test")
                    .join(directory)
                    .join("agent/sessions")
            )
        );
    }
}

#[test]
fn source_uses_the_pi_agent_directory_before_the_caller_default() {
    use std::path::Path;
    for agent in [None, Some("sandpiper")] {
        let source = rutter::cli::source(
            Harness::Pi,
            None,
            None,
            Path::new("/home/test"),
            rutter::cli::SourceDefaults {
                ai_agent: agent,
                pi_agent_dir: Some(Path::new("/custom/agent")),
                ..Default::default()
            },
        );
        assert_eq!(
            source.location,
            rutter::scope::Location::Root("/custom/agent/sessions".into())
        );
    }
}

#[test]
fn empty_pi_agent_directory_falls_back_to_the_caller_default() {
    use std::path::Path;
    let home = tempfile::tempdir().unwrap();
    for (agent, directory) in [("sandpiper", ".sandpiper"), ("pi", ".pi")] {
        let expected = home.path().join(directory).join("agent/sessions");
        let source = rutter::cli::source(
            Harness::Pi,
            None,
            None,
            home.path(),
            rutter::cli::SourceDefaults {
                ai_agent: Some(agent),
                pi_agent_dir: Some(Path::new("")),
                ..Default::default()
            },
        );
        assert_eq!(
            source.location,
            rutter::scope::Location::Root(expected.clone())
        );
        clean_command()
            .env("HOME", home.path())
            .env("AI_AGENT", agent)
            .env("PI_CODING_AGENT_DIR", "")
            .args(["--harness", "pi", "sessions"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!("no session files under {}\n", expected.display()));
    }
}

#[test]
fn pi_session_directory_takes_precedence_and_reads_files_directly() {
    use std::path::Path;
    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("flat");
    std::fs::create_dir(&sessions).unwrap();
    std::fs::copy("fixtures/sessions/--Users-me-proj-a--/2026-01-01T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000001.jsonl", sessions.join("stamp_aaaaaaaa-0000-4000-8000-000000000001.jsonl")).unwrap();
    let source = rutter::cli::source(
        Harness::Pi,
        None,
        None,
        home.path(),
        rutter::cli::SourceDefaults {
            ai_agent: Some("sandpiper"),
            pi_agent_dir: Some(Path::new("/unrelated/agent")),
            pi_session_dir: Some(&sessions),
        },
    );
    assert_eq!(
        source.location,
        rutter::scope::Location::SessionDir(sessions.clone())
    );
    clean_command()
        .env("HOME", home.path())
        .env("AI_AGENT", "sandpiper")
        .env("PI_CODING_AGENT_DIR", home.path().join("unrelated"))
        .env("PI_CODING_AGENT_SESSION_DIR", &sessions)
        .args(["--harness", "pi", "search", "--keyword", "garden"])
        .assert()
        .success()
        .stderr("")
        .stdout(
            predicate::str::contains("garden")
                .and(predicate::str::ends_with("Scope: 1 session; harness pi.\n")),
        );
}

#[test]
fn empty_pi_session_directory_falls_back_through_the_remaining_defaults() {
    use std::path::Path;
    let home = tempfile::tempdir().unwrap();
    for (agent, agent_dir, relative) in [
        ("sandpiper", Some("custom"), "custom/sessions"),
        ("sandpiper", Some(""), ".sandpiper/agent/sessions"),
        ("pi", None, ".pi/agent/sessions"),
    ] {
        let directory = agent_dir.map(|path| {
            if path.is_empty() {
                Path::new("").to_path_buf()
            } else {
                home.path().join(path)
            }
        });
        let expected = home.path().join(relative);
        let source = rutter::cli::source(
            Harness::Pi,
            None,
            None,
            home.path(),
            rutter::cli::SourceDefaults {
                ai_agent: Some(agent),
                pi_agent_dir: directory.as_deref(),
                pi_session_dir: Some(Path::new("")),
            },
        );
        assert_eq!(
            source.location,
            rutter::scope::Location::Root(expected.clone())
        );
        let mut command = clean_command();
        command
            .env("HOME", home.path())
            .env("AI_AGENT", agent)
            .env("PI_CODING_AGENT_SESSION_DIR", "");
        if let Some(directory) = directory {
            command.env("PI_CODING_AGENT_DIR", directory);
        }
        command
            .args(["--harness", "pi", "sessions"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!("no session files under {}\n", expected.display()));
    }
}

#[test]
fn pi_source_variables_expand_a_lone_tilde_and_a_tilde_slash_to_home() {
    use rutter::scope::Location;
    use std::path::Path;
    let home = tempfile::tempdir().unwrap();
    for value in ["~", "~/custom"] {
        let expanded = if value == "~" {
            home.path().to_path_buf()
        } else {
            home.path().join("custom")
        };
        for session_directory in [false, true] {
            let defaults = rutter::cli::SourceDefaults {
                pi_agent_dir: (!session_directory).then_some(Path::new(value)),
                pi_session_dir: session_directory.then_some(Path::new(value)),
                ..Default::default()
            };
            let expected = if session_directory {
                Location::SessionDir(expanded.clone())
            } else {
                Location::Root(expanded.join("sessions"))
            };
            let source = rutter::cli::source(Harness::Pi, None, None, home.path(), defaults);
            assert_eq!(source.location, expected);
            let variable = if session_directory {
                "PI_CODING_AGENT_SESSION_DIR"
            } else {
                "PI_CODING_AGENT_DIR"
            };
            clean_command()
                .env("HOME", home.path())
                .env(variable, value)
                .args(["--harness", "pi", "sessions"])
                .assert()
                .code(1)
                .stdout("")
                .stderr(format!(
                    "no session files under {}\n",
                    source.path().display()
                ));
        }
    }
}

#[test]
fn project_with_the_pi_session_directory_variable_is_a_usage_error() {
    let home = tempfile::tempdir().unwrap();
    for args in [
        vec!["sessions", "--project", "/work"],
        vec!["search", "--keyword", "garden", "--project", "/work"],
    ] {
        clean_command().env("HOME", home.path())
            .env("PI_CODING_AGENT_SESSION_DIR", home.path().join("flat"))
            .args(["--harness", "pi"]).args(args).assert().code(2).stdout("")
            .stderr("--project cannot be used when PI_CODING_AGENT_SESSION_DIR names a session directory\n");
    }
}

#[test]
fn pi_source_variables_do_not_expand_another_users_tilde() {
    use std::path::Path;
    let home = tempfile::tempdir().unwrap();
    for session_directory in [false, true] {
        let source = rutter::cli::source(
            Harness::Pi,
            None,
            None,
            home.path(),
            rutter::cli::SourceDefaults {
                pi_agent_dir: (!session_directory).then_some(Path::new("~other/store")),
                pi_session_dir: session_directory.then_some(Path::new("~other/store")),
                ..Default::default()
            },
        );
        let expected = if session_directory {
            "~other/store"
        } else {
            "~other/store/sessions"
        };
        assert_eq!(source.path(), Path::new(expected));
        let variable = if session_directory {
            "PI_CODING_AGENT_SESSION_DIR"
        } else {
            "PI_CODING_AGENT_DIR"
        };
        clean_command()
            .current_dir(home.path())
            .env("HOME", home.path())
            .env(variable, "~other/store")
            .args(["--harness", "pi", "sessions"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!("no session files under {expected}\n"));
    }
}

#[test]
fn explicit_pi_sources_override_both_source_variables() {
    use rutter::scope::Location;
    let home = tempfile::tempdir().unwrap();
    let agent = home.path().join("agent");
    let sessions = home.path().join("flat");
    let explicit = home.path().join("explicit");
    for session_directory in [false, true] {
        let source = rutter::cli::source(
            Harness::Pi,
            (!session_directory).then_some(explicit.clone()),
            session_directory.then_some(explicit.clone()),
            home.path(),
            rutter::cli::SourceDefaults {
                ai_agent: Some("sandpiper"),
                pi_agent_dir: Some(&agent),
                pi_session_dir: Some(&sessions),
            },
        );
        let expected = if session_directory {
            Location::SessionDir(explicit.clone())
        } else {
            Location::Root(explicit.clone())
        };
        assert_eq!(source.location, expected);
        let option = if session_directory {
            "--session-dir"
        } else {
            "--root"
        };
        clean_command()
            .env("HOME", home.path())
            .env("AI_AGENT", "sandpiper")
            .env("PI_CODING_AGENT_DIR", &agent)
            .env("PI_CODING_AGENT_SESSION_DIR", &sessions)
            .args(["--harness", "pi", option])
            .arg(&explicit)
            .arg("sessions")
            .assert()
            .code(1)
            .stdout("")
            .stderr(format!("no session files under {}\n", explicit.display()));
    }
    clean_command()
        .env("HOME", home.path())
        .env("PI_CODING_AGENT_DIR", &agent)
        .env("PI_CODING_AGENT_SESSION_DIR", &sessions)
        .args([
            "--harness",
            "pi",
            "--root",
            "fixtures/sessions",
            "sessions",
            "--project",
            "/Users/me/proj-a",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(predicate::str::ends_with(
            "Scope: 1 session; harness pi; project /Users/me/proj-a.\n",
        ));
    clean_command()
        .env("HOME", home.path())
        .env("PI_CODING_AGENT_SESSION_DIR", &sessions)
        .args(["--harness", "pi", "--session-dir"])
        .arg(&explicit)
        .args(["sessions", "--project", "/work"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'\n",
        );
}

#[test]
fn claude_code_default_source_ignores_pi_source_variables_and_the_sandpiper_caller() {
    let home = tempfile::tempdir().unwrap();
    let agent = home.path().join("agent");
    let sessions = home.path().join("flat");
    let source = rutter::cli::source(
        Harness::ClaudeCode,
        None,
        None,
        home.path(),
        rutter::cli::SourceDefaults {
            ai_agent: Some("sandpiper"),
            pi_agent_dir: Some(&agent),
            pi_session_dir: Some(&sessions),
        },
    );
    assert_eq!(
        source.location,
        rutter::scope::Location::Root(home.path().join(".claude/projects"))
    );
    clean_command()
        .env("HOME", home.path())
        .env("AI_AGENT", "sandpiper")
        .env("PI_CODING_AGENT_DIR", &agent)
        .env("PI_CODING_AGENT_SESSION_DIR", &sessions)
        .args(["--harness", "claude-code", "sessions", "--project", "/work"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(format!(
            "no session files under {}\n",
            source.path().display()
        ));
}

#[test]
fn help_does_not_print_a_default_path_for_root() {
    let home = tempfile::tempdir().unwrap();
    clean_command()
        .env("HOME", home.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains(".sandpiper").not());
}

#[test]
fn unknown_harness_is_a_usage_error() {
    clean_command()
        .args(["--harness", "unknown", "sessions"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("possible values: pi, claude-code"));
}

#[test]
fn harness_is_absent_without_an_option() {
    use clap::Parser;
    assert_eq!(
        rutter::cli::Cli::try_parse_from(["rutter", "sessions"])
            .unwrap()
            .harness,
        None
    );
}

#[test]
fn harness_option_parses_both_values_globally() {
    use clap::Parser;
    for (value, expected) in [("pi", Harness::Pi), ("claude-code", Harness::ClaudeCode)] {
        for args in [
            vec!["rutter", "--harness", value, "sessions"],
            vec!["rutter", "sessions", "--harness", value],
        ] {
            let cli = rutter::cli::Cli::try_parse_from(args).unwrap();
            assert_eq!(cli.harness, Some(expected));
        }
    }
}

#[test]
fn show_prints_context_without_search_output() {
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a5",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::starts_with(
                "Session aaaaaaaa-0000-4000-8000-000000000001 around entry a5\n",
            )
            .and(predicate::str::contains(
                "> 2026-01-01T09:00:05.000Z  entry a5\n",
            ))
            .and(predicate::str::contains("Not searched").not())
            .and(predicate::str::contains("score").not()),
        )
        .stderr(predicate::str::is_empty());
}

#[test]
fn show_preserves_ids_and_defaults_to_five_entries_each_way() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from([
        "rutter",
        "--root",
        "fixtures/sessions",
        "show",
        "aaaaaaaa-0000-4000-8000-000000000001",
        "--around",
        "a5",
    ])
    .unwrap();
    let rutter::cli::Command::Show {
        session_id,
        around,
        before,
        after,
    } = cli.command
    else {
        panic!("expected show command");
    };
    assert_eq!(session_id, "aaaaaaaa-0000-4000-8000-000000000001");
    assert_eq!(around, "a5");
    assert_eq!((before, after), (5, 5));
}

#[test]
fn show_rejects_empty_and_whitespace_ids_as_usage_errors() {
    for blank in ["", " \t\n", "\u{2003}"] {
        for (session, entry) in [(blank, "a5"), ("session", blank)] {
            clean_command()
                .args([
                    "--root",
                    "fixtures/sessions",
                    "show",
                    session,
                    "--around",
                    entry,
                ])
                .assert()
                .code(2)
                .stdout(predicate::str::is_empty())
                .stderr(predicate::str::contains("invalid value"));
        }
    }
}

#[test]
fn show_requires_both_session_and_anchor_ids() {
    for args in [
        vec!["show"],
        vec!["show", "session"],
        vec!["show", "--around", "a5"],
        vec!["show", "session", "--around"],
    ] {
        clean_command()
            .args(["--root", "fixtures/sessions"])
            .args(args)
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains("error:"));
    }
}

#[test]
fn show_accepts_custom_and_zero_window_counts() {
    use clap::Parser;
    for (before_value, after_value, expected) in [
        ("2", "9", (2, 9)),
        ("0", "0", (0, 0)),
        ("0", "3", (0, 3)),
        ("4", "0", (4, 0)),
    ] {
        let cli = rutter::cli::Cli::try_parse_from([
            "rutter",
            "--root",
            "fixtures/sessions",
            "show",
            "session",
            "--around",
            "anchor",
            "--before",
            before_value,
            "--after",
            after_value,
        ])
        .unwrap();
        let rutter::cli::Command::Show { before, after, .. } = cli.command else {
            panic!("expected show command");
        };
        assert_eq!((before, after), expected);
    }
}

#[test]
fn show_rejects_negative_invalid_and_overflowing_counts_as_usage_errors() {
    let overflow = format!("{}0", usize::MAX);
    for option in ["--before", "--after"] {
        for value in ["-1", "not-a-number", overflow.as_str()] {
            clean_command()
                .args([
                    "--root",
                    "fixtures/sessions",
                    "show",
                    "session",
                    "--around",
                    "anchor",
                ])
                .arg(format!("{option}={value}"))
                .assert()
                .code(2)
                .stdout(predicate::str::is_empty())
                .stderr(predicate::str::contains("invalid value"));
        }
    }
}

#[test]
fn show_accepts_root_before_and_after_subcommand() {
    use clap::Parser;
    for args in [
        [
            "rutter",
            "--root",
            "fixtures/sessions",
            "show",
            "session",
            "--around",
            "anchor",
        ],
        [
            "rutter",
            "show",
            "session",
            "--around",
            "anchor",
            "--root",
            "fixtures/sessions",
        ],
    ] {
        let cli = rutter::cli::Cli::try_parse_from(args).unwrap();
        assert_eq!(
            cli.root.as_deref(),
            Some(std::path::Path::new("fixtures/sessions"))
        );
        assert!(matches!(cli.command, rutter::cli::Command::Show { .. }));
    }
}

#[test]
fn show_help_lists_required_ids_and_window_options() {
    clean_command()
        .args(["--root", "fixtures/sessions", "show", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("<SESSION_ID>")
                .and(predicate::str::contains("--around <AROUND>"))
                .and(predicate::str::contains("--before <BEFORE>"))
                .and(predicate::str::contains("--after <AFTER>")),
        );
}

#[test]
fn sessions_defaults_to_twenty_rows_without_scope_filters() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from(["rutter", "sessions"]).unwrap();
    let rutter::cli::Command::Sessions { limit, scope } = cli.command else {
        panic!("expected sessions command");
    };
    assert_eq!(limit, 20);
    assert!(scope.project.is_none());
    assert!(scope.session.is_none());
    assert!(!scope.include_active);
    assert!(scope.since.is_none());
    assert!(scope.until.is_none());
}

#[test]
fn sessions_accepts_a_custom_limit() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from(["rutter", "sessions", "--limit", "3"]).unwrap();
    let rutter::cli::Command::Sessions { limit, .. } = cli.command else {
        panic!("expected sessions command");
    };
    assert_eq!(limit, 3);
}

#[test]
fn sessions_rejects_zero_limit_as_a_usage_error() {
    clean_command()
        .args(["--root", "fixtures/sessions", "sessions", "--limit", "0"])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("limit must be at least 1"));
}

fn parsed_scope(command: &str, args: &[&str]) -> rutter::cli::ScopeArgs {
    use clap::Parser;
    let mut input = vec!["rutter", command];
    if command == "search" {
        input.extend(["--keyword", "harbor"]);
    }
    input.extend(args);
    match rutter::cli::Cli::try_parse_from(input).unwrap().command {
        rutter::cli::Command::Search { scope, .. }
        | rutter::cli::Command::Sessions { scope, .. } => scope,
        _ => panic!("expected scoped command"),
    }
}

#[test]
fn search_and_sessions_parse_the_project_path() {
    for command in ["search", "sessions"] {
        let scope = parsed_scope(command, &["--project", "./project"]);
        assert_eq!(
            scope.project.as_deref(),
            Some(std::path::Path::new("./project"))
        );
    }
}

#[test]
fn search_and_sessions_preserve_the_session_id() {
    for command in ["search", "sessions"] {
        assert_eq!(
            parsed_scope(command, &["--session", " id "])
                .session
                .as_deref(),
            Some(" id ")
        );
    }
}

#[test]
fn search_and_sessions_parse_nested_and_default_to_top_level_only() {
    for command in ["search", "sessions"] {
        assert!(!parsed_scope(command, &[]).nested);
        assert!(parsed_scope(command, &["--nested"]).nested);
    }
}

#[test]
fn nested_search_ends_its_scope_line_with_the_nested_clause() {
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
            "--nested",
        ])
        .assert()
        .success()
        .stdout(predicate::str::ends_with("; nested sessions included.\n"));
}

#[test]
fn search_and_sessions_help_describes_nested_session_files() {
    for command in ["search", "sessions"] {
        clean_command()
            .args([command, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("--nested"))
            .stdout(predicate::str::contains(
                "Also read session files nested under each selected session, such as sub-agent transcripts",
            ));
    }
}

#[test]
fn search_and_sessions_parse_include_active() {
    for command in ["search", "sessions"] {
        assert!(parsed_scope(command, &["--include-active"]).include_active);
    }
}

#[test]
fn search_and_sessions_preserve_since_for_time_parsing() {
    for command in ["search", "sessions"] {
        assert_eq!(
            parsed_scope(command, &["--since", "2026-01-02"])
                .since
                .as_deref(),
            Some("2026-01-02")
        );
    }
}

#[test]
fn search_and_sessions_preserve_until_for_time_parsing() {
    for command in ["search", "sessions"] {
        assert_eq!(
            parsed_scope(command, &["--until", "2026-01-03T00:00:00Z"])
                .until
                .as_deref(),
            Some("2026-01-03T00:00:00Z")
        );
    }
}

#[test]
fn sessions_project_and_session_are_conflicting_usage_options() {
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "sessions",
            "--project",
            "/project",
            "--session",
            "id",
        ])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn sessions_project_and_session_dir_are_usage_errors_in_either_order() {
    for args in [
        [
            "--session-dir",
            "fixtures/sessions/--Users-me-proj-b--",
            "sessions",
            "--project",
            "/project",
        ],
        [
            "sessions",
            "--project",
            "/project",
            "--session-dir",
            "fixtures/sessions/--Users-me-proj-b--",
        ],
    ] {
        clean_command()
            .args(args)
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr("the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'\n");
    }
}

#[test]
fn sessions_help_names_the_limit_and_all_scope_options() {
    clean_command()
        .args(["sessions", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Usage: rutter sessions")
                .and(predicate::str::contains("--limit <LIMIT>"))
                .and(predicate::str::contains("[default: 20]"))
                .and(predicate::str::contains("--project <PATH>"))
                .and(predicate::str::contains("--session <SESSION_ID>"))
                .and(predicate::str::contains("--since <TIME>"))
                .and(predicate::str::contains("--until <TIME>"))
                .and(predicate::str::contains("--include-active")),
        );
}

#[test]
fn sessions_invalid_since_is_a_usage_error_with_the_accepted_forms() {
    clean_command()
        .args(["--root", "fixtures/sessions", "sessions", "--since", "7d"])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr("invalid --since value '7d'; use YYYY-MM-DD or an RFC 3339 timestamp\n");
}

#[test]
fn sessions_rejects_blank_session_and_empty_project_values() {
    for (option, value) in [
        ("--session", ""),
        ("--session", " \t\n"),
        ("--session", "\u{2003}"),
        ("--project", ""),
    ] {
        clean_command()
            .args(["--root", "fixtures/sessions", "sessions", option, value])
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains("error:"));
    }
}

#[test]
fn sessions_invalid_until_is_a_usage_error_with_the_accepted_forms() {
    clean_command()
        .args(["--root", "fixtures/sessions", "sessions", "--until", "7d"])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr("invalid --until value '7d'; use YYYY-MM-DD or an RFC 3339 timestamp\n");
}

#[test]
fn help_lists_search() {
    clean_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("search"));
}

#[test]
fn search_requires_keyword() {
    clean_command()
        .args(["--root", "fixtures/sessions", "search"])
        .assert()
        .code(2);
}

#[test]
fn search_rejects_empty_and_whitespace_keywords() {
    for keyword in ["", "  \t  ", "\u{2003}", "\u{3000}"] {
        clean_command()
            .args([
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                keyword,
            ])
            .assert()
            .code(2)
            .stderr(predicate::str::contains("keyword must contain a term"));
    }
}

#[test]
fn search_parses_keyword_into_normalized_deduplicated_terms() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from([
        "rutter",
        "--root",
        "fixtures/sessions",
        "search",
        "--keyword",
        " ＦＯＯ\tÉCOLE foo école ",
    ])
    .unwrap();
    let rutter::cli::Command::Search { keyword, .. } = cli.command else {
        panic!("expected search command");
    };
    assert_eq!(keyword.as_slice(), ["foo", "école"]);
}

#[test]
fn search_rejects_zero_limit() {
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "hello",
            "--limit",
            "0",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid value"));
}

#[test]
fn search_accepts_root_before_and_after_subcommand() {
    for args in [
        [
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "hello",
        ],
        [
            "search",
            "--keyword",
            "hello",
            "--root",
            "fixtures/sessions",
        ],
    ] {
        clean_command().args(args).assert().success();
    }
}

#[test]
fn search_defaults_to_home_session_directory_and_twenty_hits() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from(["rutter", "search", "--keyword", "hello"]).unwrap();
    assert_eq!(
        rutter::cli::source(
            cli.harness.unwrap_or(Harness::Pi),
            cli.root,
            cli.session_dir,
            std::path::Path::new("/home/test"),
            Default::default()
        )
        .path(),
        std::path::Path::new("/home/test/.pi/agent/sessions")
    );
    let rutter::cli::Command::Search { limit, .. } = cli.command else {
        panic!("expected search command");
    };
    assert_eq!(limit, 20);
}

#[test]
fn no_selection_defaults_to_user_and_assistant() {
    use rutter::{block::Kind, cli::searched_kinds};
    assert_eq!(
        searched_kinds(&[], &[]).unwrap(),
        vec![Kind::User, Kind::Assistant]
    );
}

#[test]
fn include_replaces_the_default() {
    use rutter::{block::Kind, cli::searched_kinds};
    assert_eq!(
        searched_kinds(&["thinking".into()], &[]).unwrap(),
        vec![Kind::Thinking]
    );
}

#[test]
fn include_all_selects_all_kinds() {
    assert_eq!(
        rutter::cli::searched_kinds(&["all".into()], &[]).unwrap(),
        rutter::block::Kind::ALL
    );
}

#[test]
fn exclude_removes_from_default_and_include() {
    use rutter::{block::Kind, cli::searched_kinds};
    assert_eq!(
        searched_kinds(&[], &["user".into()]).unwrap(),
        vec![Kind::Assistant]
    );
    assert_eq!(
        searched_kinds(&["thinking".into(), "user".into()], &["thinking".into()]).unwrap(),
        vec![Kind::User]
    );
}

#[test]
fn repeats_collapse_and_selection_is_canonical() {
    use rutter::{block::Kind, cli::searched_kinds};
    assert_eq!(
        searched_kinds(&["thinking".into(), "user".into(), "user".into()], &[]).unwrap(),
        vec![Kind::User, Kind::Thinking]
    );
}

#[test]
fn unknown_names_report_valid_names_for_each_option() {
    for (include, exclude, include_all) in [
        (vec!["nonsense".into()], vec![], true),
        (vec![], vec!["nonsense".into()], false),
        (vec!["all".into(), "nonsense".into()], vec![], true),
    ] {
        let error = rutter::cli::searched_kinds(&include, &exclude).unwrap_err();
        for kind in rutter::block::Kind::ALL {
            assert!(error.contains(&kind.to_string()), "{error}");
        }
        if include_all {
            assert!(error.contains("all"));
        }
    }
}

#[test]
fn exclude_all_is_an_error() {
    assert!(rutter::cli::searched_kinds(&[], &["all".into()]).is_err());
}

#[test]
fn empty_selection_is_an_error() {
    assert!(rutter::cli::searched_kinds(&["user".into()], &["user".into()]).is_err());
}

#[test]
fn search_accepts_repeated_comma_separated_kind_options() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from([
        "rutter",
        "search",
        "--keyword",
        "garden",
        "--kinds",
        "user,assistant",
        "--kinds",
        "thinking",
        "--exclude",
        "user,assistant",
        "--exclude",
        "tool_call",
    ])
    .unwrap();
    let rutter::cli::Command::Search { kinds, exclude, .. } = cli.command else {
        panic!("expected search command");
    };
    assert_eq!(kinds, ["user", "assistant", "thinking"]);
    assert_eq!(exclude, ["user", "assistant", "tool_call"]);
}

#[test]
fn invalid_kind_selections_exit_with_usage_error() {
    for args in [
        vec!["--kinds", "nonsense"],
        vec!["--exclude", "all"],
        vec!["--kinds", "user", "--exclude", "user"],
    ] {
        clean_command()
            .args([
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                "garden",
            ])
            .args(args)
            .assert()
            .code(2)
            .stderr(predicate::str::is_empty().not());
    }
}

#[test]
fn scope_preserves_the_nested_option() {
    for nested in [false, true] {
        let scope = rutter::cli::scope(
            Harness::Pi,
            None,
            None,
            false,
            nested,
            vec![],
            std::path::Path::new("/work"),
        );
        assert_eq!(scope.nested, nested);
    }
}

#[test]
fn scope_defaults_to_all_sessions_without_an_active_id() {
    use std::path::Path;
    assert_eq!(
        rutter::cli::scope(
            Harness::Pi,
            None,
            None,
            false,
            false,
            vec![],
            Path::new("/work")
        ),
        rutter::scope::Scope {
            nested: false,
            target: rutter::scope::Target::All,
            active: vec![],
            active_file: None,
        }
    );
}

#[test]
fn scope_keeps_only_nonempty_active_ids_unless_included() {
    use std::path::Path;
    for (active, include, expected) in [
        (None, false, None),
        (Some(""), false, None),
        (Some("active"), false, Some("active")),
        (Some("active"), true, None),
        (Some(" "), false, Some(" ")),
    ] {
        let scope = rutter::cli::scope(
            Harness::Pi,
            None,
            None,
            include,
            false,
            active.into_iter().map(str::to_owned).collect(),
            Path::new("/work"),
        );
        assert_eq!(
            scope.active,
            expected.into_iter().map(str::to_owned).collect::<Vec<_>>()
        );
    }
}

#[test]
fn scope_resolves_projects_and_preserves_session_ids() {
    use rutter::scope::{Project, Target};
    use std::path::Path;
    let cwd = Path::new("/work");
    assert_eq!(
        rutter::cli::scope(
            Harness::Pi,
            Some(Path::new("./project")),
            None,
            false,
            false,
            vec![],
            cwd
        )
        .target,
        Target::Project(Project::resolve(
            rutter::harness::Harness::Pi,
            Path::new("project"),
            cwd
        ))
    );
    assert_eq!(
        rutter::cli::scope(
            Harness::Pi,
            None,
            Some(" id ".into()),
            false,
            false,
            vec![],
            cwd
        )
        .target,
        Target::Session(" id ".into())
    );
}

#[test]
fn project_and_session_options_conflict() {
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
            "--project",
            "/Users/me/proj-b",
            "--session",
            "aaaaaaaa-0000-4000-8000-000000000001",
        ])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn search_rejects_blank_session_and_empty_project_values() {
    for (option, value) in [
        ("--session", ""),
        ("--session", " \t\n"),
        ("--session", "\u{2003}"),
        ("--project", ""),
    ] {
        clean_command()
            .args([
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                "harbor",
                option,
                value,
            ])
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains("error:"));
    }
}

#[test]
fn invalid_time_options_are_usage_errors_with_the_accepted_forms() {
    for option in ["--since", "--until"] {
        for value in ["", "7d", "2026-01-01T09:00:00", "2026-02-30"] {
            clean_command()
                .env("TZ", "America/Chicago")
                .args([
                    "--root",
                    "fixtures/sessions",
                    "search",
                    "--keyword",
                    "harbor",
                    option,
                    value,
                ])
                .assert()
                .code(2)
                .stdout(predicate::str::is_empty())
                .stderr(predicate::eq(format!(
                    "invalid {option} value '{value}'; use YYYY-MM-DD or an RFC 3339 timestamp\n"
                )));
        }
    }
}

#[test]
fn search_help_names_scope_options_and_their_values() {
    clean_command()
        .args(["search", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("--project <PATH>")
                .and(predicate::str::contains("--session <SESSION_ID>"))
                .and(predicate::str::contains("--since <TIME>"))
                .and(predicate::str::contains("--until <TIME>"))
                .and(predicate::str::contains("--include-active")),
        );
}

mod session_dir {
    use assert_cmd::Command;
    use predicates::prelude::*;

    const PROJECT_B: &str = "fixtures/sessions/--Users-me-proj-b--";
    const SESSION_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

    fn rutter() -> Command {
        let mut command = crate::clean_command();
        command
            .env_remove("PI_SESSION_ID")
            .env_remove("PI_SESSION_FILE")
            .env_remove("CLAUDE_CODE_SESSION_ID");
        command
    }

    #[test]
    fn search_reads_session_files_directly_inside_the_directory() {
        rutter()
            .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
            .assert()
            .success()
            .stdout(
                predicate::str::contains("Scope: 1 session; harness pi.\n")
                    .and(predicate::str::contains("2 matches")),
            );
    }

    #[test]
    fn show_reads_the_session_from_the_directory_without_deeper_files() {
        rutter()
            .args([
                "--session-dir",
                PROJECT_B,
                "show",
                SESSION_B,
                "--around",
                "b5",
                "--before",
                "1",
                "--after",
                "1",
            ])
            .assert()
            .success()
            .stdout(predicate::str::contains("lighthouse"))
            .stderr(predicate::str::is_empty());
    }

    #[test]
    fn root_and_session_dir_together_are_a_usage_error() {
        rutter()
            .args([
                "--root",
                "fixtures/sessions",
                "--session-dir",
                PROJECT_B,
                "search",
                "--keyword",
                "harbor",
            ])
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains(
                "the argument '--root <ROOT>' cannot be used with '--session-dir <SESSION_DIR>'",
            ));
    }

    #[test]
    fn project_and_session_dir_together_are_a_usage_error_in_either_order() {
        for args in [
            [
                "--session-dir",
                PROJECT_B,
                "search",
                "--keyword",
                "harbor",
                "--project",
                "/x",
            ],
            [
                "search",
                "--keyword",
                "harbor",
                "--project",
                "/x",
                "--session-dir",
                PROJECT_B,
            ],
        ] {
            rutter()
                .args(args)
                .assert()
                .code(2)
                .stdout(predicate::str::is_empty())
                .stderr(predicate::str::contains(
                    "the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'",
                ));
        }
    }

    fn write_session(path: &std::path::Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let line = serde_json::json!({"type":"message","id":"m1","timestamp":"2026-01-01T09:00:00.000Z","message":{"role":"user","content":text}});
        std::fs::write(path, line.to_string()).unwrap();
    }

    #[test]
    fn backups_and_nested_transcripts_are_not_searched() {
        let dir = tempfile::tempdir().unwrap();
        write_session(&dir.path().join("t_real.jsonl"), "zebra kept");
        write_session(
            &dir.path().join("t_real.jsonl.bak-20260723-151303"),
            "zebra backup",
        );
        write_session(
            &dir.path().join("subagents/worker/t_deep.jsonl"),
            "zebra deep",
        );
        rutter()
            .arg("--session-dir")
            .arg(dir.path())
            .args(["search", "--keyword", "zebra"])
            .assert()
            .success()
            .stdout(
                predicate::str::contains("1 match")
                    .and(predicate::str::contains("Scope: 1 session; harness pi.\n"))
                    .and(predicate::str::contains(dir.path().to_str().unwrap()).not()),
            );
    }

    #[test]
    fn missing_and_empty_directories_fail_naming_the_directory() {
        let parent = tempfile::tempdir().unwrap();
        let missing = parent.path().join("missing");
        let empty = parent.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        for dir in [missing, empty] {
            rutter()
                .arg("--session-dir")
                .arg(&dir)
                .args(["search", "--keyword", "zebra"])
                .assert()
                .code(1)
                .stdout(predicate::str::is_empty())
                .stderr(format!("no session files under {}\n", dir.display()));
        }
    }

    #[test]
    fn session_option_narrows_a_session_directory() {
        rutter()
            .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
            .args(["--session", SESSION_B])
            .assert()
            .success()
            .stdout(predicate::str::contains("Scope: 1 session"));
        rutter()
            .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
            .args(["--session", "nope"])
            .assert()
            .code(1)
            .stderr("session nope not found\n");
    }

    #[test]
    fn time_bounds_apply_in_a_session_directory() {
        rutter()
            .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
            .args(["--since", "2999-01-01"])
            .assert()
            .success()
            .stdout(predicate::str::contains("No matches in user, assistant."));
    }

    #[test]
    fn the_active_session_is_left_out_of_a_session_directory_unless_included() {
        let run = |extra: &[&str]| {
            rutter()
                .env("PI_SESSION_ID", SESSION_B)
                .env_remove("CLAUDE_CODE_SESSION_ID")
                .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
                .args(extra)
                .assert()
                .success()
                .get_output()
                .stdout
                .clone()
        };
        let excluded = String::from_utf8(run(&[])).unwrap();
        assert!(excluded.contains("Scope: 0 sessions"), "{excluded}");
        let included = String::from_utf8(run(&["--include-active"])).unwrap();
        assert!(
            included.contains("Scope: 1 session; harness pi."),
            "{included}"
        );
    }

    #[test]
    fn session_dir_is_accepted_before_and_after_the_subcommand() {
        for args in [
            ["--session-dir", PROJECT_B, "search", "--keyword", "harbor"],
            ["search", "--keyword", "harbor", "--session-dir", PROJECT_B],
        ] {
            rutter()
                .args(args)
                .assert()
                .success()
                .stdout(predicate::str::contains("Scope: 1 session; harness pi.\n"));
        }
        rutter()
            .args([
                "show",
                SESSION_B,
                "--around",
                "b5",
                "--session-dir",
                PROJECT_B,
            ])
            .assert()
            .success();
    }

    #[test]
    fn show_names_the_directory_when_the_session_has_no_file() {
        for option in ["--root", "--session-dir"] {
            rutter()
                .args([option, PROJECT_B, "show", "nope", "--around", "b5"])
                .assert()
                .code(1)
                .stderr(format!("session nope not found under {PROJECT_B}\n"));
        }
    }

    #[test]
    fn source_is_the_session_directory_when_one_is_given() {
        use rutter::scope::{Location, Source};
        assert_eq!(
            rutter::cli::source(
                rutter::harness::Harness::Pi,
                Some("root".into()),
                Some("sessions".into()),
                std::path::Path::new("/home/test"),
                Default::default()
            ),
            Source {
                harness: rutter::harness::Harness::Pi,
                location: Location::SessionDir("sessions".into())
            }
        );
        assert_eq!(
            rutter::cli::source(
                rutter::harness::Harness::Pi,
                Some("root".into()),
                None,
                std::path::Path::new("/home/test"),
                Default::default()
            ),
            Source {
                harness: rutter::harness::Harness::Pi,
                location: Location::Root("root".into())
            }
        );
    }
}

#[test]
fn root_option_names_the_session_root_and_dir_is_not_an_option() {
    clean_command()
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
        ])
        .assert()
        .success()
        .stdout(predicate::str::ends_with(
            "Scope: 2 sessions; harness pi.\n",
        ));
    clean_command()
        .args([
            "--dir",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--dir"));
}

#[test]
fn a_closed_standard_output_exits_successfully_without_a_message() {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin!("rutter"));
    for variable in [
        "AI_AGENT",
        "PI_CODING_AGENT_DIR",
        "PI_CODING_AGENT_SESSION_DIR",
        "PI_SESSION_ID",
        "PI_SESSION_FILE",
        "CLAUDE_CODE_SESSION_ID",
        "SANDPIPER_SESSION_ID",
        "SANDPIPER_SESSION_FILE",
    ] {
        command.env_remove(variable);
    }
    let mut child = command
        .args([
            "--root",
            "fixtures/sessions",
            "show",
            "aaaaaaaa-0000-4000-8000-000000000001",
            "--around",
            "a1",
            "--after",
            "300",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn project_expands_a_lone_tilde_to_home_for_each_harness() {
    for (harness, root) in [
        ("pi", "fixtures/sessions"),
        ("claude-code", "fixtures/claude-code/projects"),
    ] {
        clean_command()
            .env("HOME", "/Users/me/proj-a")
            .args([
                "--harness",
                harness,
                "--root",
                root,
                "sessions",
                "--project=~",
            ])
            .assert()
            .success()
            .stderr("")
            .stdout(predicate::str::ends_with(format!(
                "Scope: 1 session; harness {harness}; project /Users/me/proj-a.\n"
            )));
    }
}

#[test]
fn project_expands_a_leading_tilde_slash_before_resolving_parent_components() {
    for (harness, root) in [
        ("pi", "fixtures/sessions"),
        ("claude-code", "fixtures/claude-code/projects"),
    ] {
        clean_command()
            .env("HOME", "/Users/me")
            .args([
                "--harness",
                harness,
                "--root",
                root,
                "search",
                "--keyword",
                "harbor",
                "--project=~/other/../proj-a",
            ])
            .assert()
            .success()
            .stderr("")
            .stdout(predicate::str::ends_with(format!(
                "Scope: 1 session; harness {harness}; project /Users/me/proj-a.\n"
            )));
    }
}

fn clean_command() -> Command {
    let mut command = Command::new(assert_cmd::cargo::cargo_bin!("rutter"));
    for variable in [
        "AI_AGENT",
        "PI_CODING_AGENT_DIR",
        "PI_CODING_AGENT_SESSION_DIR",
        "PI_SESSION_ID",
        "SANDPIPER_SESSION_ID",
        "PI_SESSION_FILE",
        "SANDPIPER_SESSION_FILE",
        "CLAUDE_CODE_SESSION_ID",
    ] {
        command.env_remove(variable);
    }
    command
}

#[test]
fn binary_defaults_to_the_callers_harness() {
    for (agent, harness, root) in [
        (Some("sandpiper"), "pi", "fixtures/sessions"),
        (Some("pi"), "pi", "fixtures/sessions"),
        (
            Some("claude-code_2-1-322_agent"),
            "claude-code",
            "fixtures/claude-code/projects",
        ),
        (Some("unknown"), "pi", "fixtures/sessions"),
        (None, "pi", "fixtures/sessions"),
    ] {
        let mut command = clean_command();
        if let Some(agent) = agent {
            command.env("AI_AGENT", agent);
        }
        command
            .args(["--root", root, "sessions"])
            .assert()
            .success()
            .stdout(predicates::str::ends_with(format!(
                "Scope: 2 sessions; harness {harness}.\n"
            )));
    }
}

#[test]
fn explicit_harness_wins_over_the_caller() {
    for (agent, harness, root) in [
        ("claude-code_test", "pi", "fixtures/sessions"),
        ("sandpiper", "claude-code", "fixtures/claude-code/projects"),
    ] {
        clean_command()
            .env("AI_AGENT", agent)
            .args(["--harness", harness, "--root", root, "sessions"])
            .assert()
            .success()
            .stdout(predicates::str::ends_with(format!(
                "Scope: 2 sessions; harness {harness}.\n"
            )));
    }
}

#[test]
fn scope_filters_empty_ids_from_a_set_and_can_include_them_all() {
    for (include, expected) in [(false, vec!["one", "two"]), (true, vec![])] {
        let scope = rutter::cli::scope(
            Harness::Pi,
            None,
            None,
            include,
            false,
            vec!["".into(), "one".into(), "".into(), "two".into()],
            std::path::Path::new("/work"),
        );
        assert_eq!(scope.active, expected);
    }
}

#[test]
fn kinds_option_sets_the_searched_kinds_and_include_is_not_an_option() {
    clean_command()
        .env_remove("PI_SESSION_ID")
        .env_remove("PI_SESSION_FILE")
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "beacon",
            "--kinds",
            "tool_result",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("2 matches in tool_result.\n"));
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "beacon",
            "--kinds",
            "nonsense",
        ])
        .assert()
        .code(2)
        .stderr("invalid --kinds kind 'nonsense'; valid names: user, assistant, thinking, tool_call, tool_result, custom_message, all\n");
    clean_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "beacon",
            "--include",
            "tool_result",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("--include"));
}

#[test]
fn search_help_lists_the_kind_names_and_says_kinds_replaces_the_default() {
    clean_command()
        .args(["search", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "user, assistant, thinking, tool_call, tool_result, custom_message, or all",
        ))
        .stdout(predicate::str::contains(
            "replacing the default user,assistant",
        ));
}

#[test]
fn every_command_and_option_has_a_description() {
    use clap::CommandFactory;
    let mut command = rutter::cli::Cli::command();
    command.build();
    let mut missing = Vec::new();
    if command.get_about().is_none() {
        missing.push("rutter".to_owned());
    }
    for subcommand in command.get_subcommands() {
        if subcommand.get_about().is_none() {
            missing.push(subcommand.get_name().to_owned());
        }
        for argument in subcommand.get_arguments() {
            if argument.get_help().is_none() {
                missing.push(format!("{} {}", subcommand.get_name(), argument.get_id()));
            }
        }
    }
    for argument in command.get_arguments() {
        if argument.get_help().is_none() {
            missing.push(format!("rutter {}", argument.get_id()));
        }
    }
    assert!(missing.is_empty(), "no description: {missing:?}");
}
