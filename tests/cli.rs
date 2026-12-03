use predicates::prelude::*;
use rutter::cli::ScopeArgs;
use rutter::harness::Harness;

mod common;

use common::scrubbed_command;

#[test]
fn version_flags_print_the_package_version() {
    for flag in ["--version", "-V"] {
        scrubbed_command()
            .arg(flag)
            .assert()
            .success()
            .stderr("")
            .stdout(concat!("rutter ", env!("CARGO_PKG_VERSION"), "\n"));
    }
}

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
            let mut command = scrubbed_command();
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
    scrubbed_command()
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
    scrubbed_command()
        .env("HOME", home.path())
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
            let mut command = crate::scrubbed_command();
            command.args(["--root", "fixtures/sessions"]);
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
    let scope = ScopeArgs {
        project: Some("./a/../b".into()),
        ..Default::default()
    }
    .resolve(Harness::ClaudeCode, std::path::Path::new("/work"), &|_| {
        None
    })
    .unwrap();
    let rutter::scope::Target::Project(project) = scope.target else {
        panic!("expected project")
    };
    assert_eq!(project.path(), std::path::Path::new("/work/b"));
    assert!(project.matches("-work-b"));
}

#[test]
fn source_precedence_uses_the_first_applicable_location() {
    use clap::Parser;
    use rutter::cli::Cli;
    use rutter::scope::{Location, Source};

    use Harness::{ClaudeCode, Pi};
    let root = |path: &str| Location::Root(path.into());
    let dir = |path: &str| Location::SessionDir(path.into());
    let pi_root = root("/home/test/.pi/agent/sessions");
    let sandpiper_root = root("/home/test/.sandpiper/agent/sessions");
    let claude_root = root("/home/test/.claude/projects");
    let sandpiper = Some("sandpiper");
    let claude = Some("claude-code_agent");
    let agent = Some("/custom/agent");
    let flat = Some("/custom/flat");
    let empty = Some("");
    #[rustfmt::skip]
    let cases = [
        // AI_AGENT, pi agent dir, pi session dir, CLI flags, expected harness and location
        (None,                   None,            None,             "",                       Pi,         pi_root.clone()),
        (sandpiper,              None,            None,             "",                       Pi,         sandpiper_root.clone()),
        (Some("sandpiper_test"), None,            None,             "",                       Pi,         pi_root.clone()),
        (Some("pi"),             None,            empty,            "",                       Pi,         pi_root.clone()),
        (claude,                 None,            None,             "--harness pi",           Pi,         pi_root.clone()),
        (empty,                  None,            None,             "",                       Pi,         pi_root.clone()),
        (None,                   agent,           None,             "",                       Pi,         root("/custom/agent/sessions")),
        (sandpiper,              agent,           empty,            "",                       Pi,         root("/custom/agent/sessions")),
        (sandpiper,              empty,           empty,            "",                       Pi,         sandpiper_root),
        (Some("pi"),             empty,           None,             "",                       Pi,         pi_root),
        (sandpiper,              agent,           flat,             "",                       Pi,         dir("/custom/flat")),
        (None,                   Some("~"),       None,             "",                       Pi,         root("/home/test/sessions")),
        (None,                   Some("~/store"), None,             "",                       Pi,         root("/home/test/store/sessions")),
        (None,                   None,            Some("~"),        "",                       Pi,         dir("/home/test")),
        (None,                   None,            Some("~/store"),  "",                       Pi,         dir("/home/test/store")),
        (None,                   Some("~me/dir"), None,             "",                       Pi,         root("~me/dir/sessions")),
        (None,                   None,            Some("~me/dir"),  "",                       Pi,         dir("~me/dir")),
        (sandpiper,              agent,           flat,             "--root override",        Pi,         root("override")),
        (sandpiper,              agent,           flat,             "--session-dir override", Pi,         dir("override")),
        (sandpiper,              agent,           flat,             "--harness claude-code",   ClaudeCode, claude_root.clone()),
        (claude,                 None,            None,             "",                       ClaudeCode, claude_root),
        (claude,                 None,            None,             "--root override",        ClaudeCode, root("override")),
        (claude,                 None,            None,             "--session-dir override", ClaudeCode, dir("override")),
    ];
    for (agent, agent_dir, session_dir, flags, harness, location) in cases {
        let cli = Cli::try_parse_from(
            ["rutter", "sessions"]
                .into_iter()
                .chain(flags.split_whitespace()),
        )
        .unwrap();
        let source = cli
            .source(&|name| {
                match name {
                    "HOME" => Some("/home/test"),
                    "AI_AGENT" => agent,
                    "PI_CODING_AGENT_DIR" => agent_dir,
                    "PI_CODING_AGENT_SESSION_DIR" => session_dir,
                    _ => None,
                }
                .map(Into::into)
            })
            .unwrap();
        assert_eq!(
            source,
            Source { harness, location },
            "{flags}: {agent:?}, {agent_dir:?}, {session_dir:?}"
        );
    }
}

#[test]
fn pi_binary_reads_files_directly_from_the_session_directory_variable() {
    let home = tempfile::tempdir().unwrap();
    scrubbed_command()
        .env("HOME", home.path())
        .env(
            "PI_CODING_AGENT_SESSION_DIR",
            "fixtures/sessions/--Users-me-proj-a--",
        )
        .args(["search", "--keyword", "garden"])
        .assert()
        .success()
        .stderr("")
        .stdout(
            predicate::str::contains("garden")
                .and(predicate::str::ends_with("Scope: 1 session; harness pi.\n")),
        );
}

#[test]
fn project_with_the_pi_session_directory_variable_is_a_usage_error() {
    let home = tempfile::tempdir().unwrap();
    for args in [
        vec!["sessions", "--project", "/work"],
        vec!["search", "--keyword", "garden", "--project", "/work"],
    ] {
        scrubbed_command().env("HOME", home.path())
            .env("PI_CODING_AGENT_SESSION_DIR", home.path().join("flat"))
            .args(["--harness", "pi"]).args(args).assert().code(2).stdout("")
            .stderr("--project cannot be used when PI_CODING_AGENT_SESSION_DIR names a session directory\n");
    }
}

#[test]
fn explicit_root_allows_project_with_the_session_directory_variable() {
    let home = tempfile::tempdir().unwrap();
    scrubbed_command()
        .env("HOME", home.path())
        .env("PI_CODING_AGENT_SESSION_DIR", home.path().join("flat"))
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
}

#[test]
fn help_does_not_print_a_default_path_for_root() {
    let home = tempfile::tempdir().unwrap();
    scrubbed_command()
        .env("HOME", home.path())
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains(".sandpiper").not());
}

#[test]
fn unknown_harness_is_a_usage_error() {
    scrubbed_command()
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
    scrubbed_command()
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
        ..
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
            scrubbed_command()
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
        scrubbed_command()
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
            scrubbed_command()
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
fn show_help_lists_required_ids_window_options_and_kind_selection() {
    scrubbed_command()
        .args(["--root", "fixtures/sessions", "show", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("<SESSION_ID>")
                .and(predicate::str::contains("--around <AROUND>"))
                .and(predicate::str::contains("--before <BEFORE>"))
                .and(predicate::str::contains("--after <AFTER>"))
                .and(predicate::str::contains("--kinds <KINDS>"))
                .and(predicate::str::contains("--exclude <KINDS>"))
                .and(predicate::str::contains(
                    "Entries with a selected kind to print before the anchor",
                ))
                .and(predicate::str::contains(
                    "Entries with a selected kind to print after the anchor",
                ))
                .and(predicate::str::contains(
                    "user, assistant, thinking, tool_call, tool_result, custom_message, error, or all for every kind but error",
                ))
                .and(predicate::str::contains(
                    "replacing the default of every kind",
                )),
        );
}

#[test]
fn show_and_search_report_the_same_kind_usage_errors() {
    let valid = "user, assistant, thinking, tool_call, tool_result, custom_message, error";
    for (options, message) in [
        (
            vec!["--kinds", "all,nonsense"],
            format!("invalid --kinds kind 'nonsense'; valid names: {valid}, all\n"),
        ),
        (
            vec!["--exclude", "all"],
            format!("invalid --exclude kind 'all'; valid names: {valid}\n"),
        ),
        (
            vec!["--kinds", "user", "--exclude", "user"],
            "selection must include at least one kind\n".into(),
        ),
    ] {
        for args in [
            ["show", "missing", "--around", "missing"].as_slice(),
            ["search", "--keyword", "garden"].as_slice(),
        ] {
            scrubbed_command()
                .args(["--root", "fixtures/sessions", "--format", "json"])
                .args(args)
                .args(&options)
                .assert()
                .code(2)
                .stdout("")
                .stderr(message.clone());
        }
    }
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
    assert!(scope.exclude_project.is_empty());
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
    scrubbed_command()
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
    scrubbed_command()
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
        scrubbed_command()
            .args([command, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("--nested"))
            .stdout(predicate::str::contains(
                "Also read the nested sessions of each selected session, such as sub-agent transcripts",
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
    scrubbed_command()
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
fn exclude_project_conflicts_with_session_for_all_scoped_commands() {
    for args in [
        &["sessions"][..],
        &["search", "--keyword", "harbor"],
        &["tools"],
    ] {
        scrubbed_command()
            .args(["--root", "fixtures/sessions"])
            .args(args)
            .args(["--exclude-project", "/private/*", "--session", "id"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains(
                "the argument '--exclude-project <PATH>' cannot be used with '--session <SESSION_ID>'",
            ));
    }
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
        scrubbed_command()
            .args(args)
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr("the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'\n");
    }
}

#[test]
fn exclude_project_is_refused_when_either_source_names_a_session_directory() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_str().unwrap();
    let options = ["--exclude-project", "/private/*"];
    for args in [
        &["sessions"][..],
        &["search", "--keyword", "harbor"],
        &["tools"],
    ] {
        for harness in ["pi", "claude-code"] {
            for before_command in [false, true] {
                let mut command = scrubbed_command();
                command.args(["--harness", harness]);
                if before_command {
                    command.args(["--session-dir", path]);
                }
                command.args(args).args(options);
                if !before_command {
                    command.args(["--session-dir", path]);
                }
                command.assert().code(2).stdout("").stderr(
                    "the argument '--exclude-project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'\n",
                );
            }
        }
        scrubbed_command()
            .env("PI_CODING_AGENT_SESSION_DIR", path)
            .args(args)
            .args(options)
            .assert()
            .code(2)
            .stdout("")
            .stderr("--exclude-project cannot be used when PI_CODING_AGENT_SESSION_DIR names a session directory\n");
    }
}

#[test]
fn sessions_help_names_the_limit_and_all_scope_options() {
    scrubbed_command()
        .args(["sessions", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Usage: rutter sessions")
                .and(predicate::str::contains("--limit <LIMIT>"))
                .and(predicate::str::contains("[default: 20]"))
                .and(predicate::str::contains("--project <PATH>"))
                .and(predicate::str::contains("--exclude-project <PATH>"))
                .and(predicate::str::contains("Only sessions of this project. A value with * or ? is a pattern for project folder names, or for Codex working directories"))
                .and(predicate::str::contains("Leave out this project. Repeat to leave out more projects. A value with * or ? is a pattern for project folder names, or for Codex working directories"))
                .and(predicate::str::contains("--session <SESSION_ID>"))
                .and(predicate::str::contains("--since <TIME>"))
                .and(predicate::str::contains("--until <TIME>"))
                .and(predicate::str::contains("--include-active")),
        );
}

#[test]
fn sessions_invalid_since_is_a_usage_error_with_the_accepted_forms() {
    scrubbed_command()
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
        scrubbed_command()
            .args(["--root", "fixtures/sessions", "sessions", option, value])
            .assert()
            .code(2)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains("error:"));
    }
}

#[test]
fn sessions_invalid_until_is_a_usage_error_with_the_accepted_forms() {
    scrubbed_command()
        .args(["--root", "fixtures/sessions", "sessions", "--until", "7d"])
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr("invalid --until value '7d'; use YYYY-MM-DD or an RFC 3339 timestamp\n");
}

#[test]
fn help_lists_search() {
    scrubbed_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("search"));
}

#[test]
fn search_accepts_a_regex_without_a_keyword() {
    scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--regex",
            "harb[ou]r",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(predicate::str::contains("3 matches in user, assistant."));
}

#[test]
fn search_rejects_keyword_and_regex_together_in_either_order() {
    for options in [
        ["--keyword", "harbor", "--regex", "harb[ou]r"],
        ["--regex", "harb[ou]r", "--keyword", "harbor"],
    ] {
        scrubbed_command()
            .args(["--root", "fixtures/sessions", "search"])
            .args(options)
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains("cannot be used with"));
    }
}

#[test]
fn search_reports_regex_syntax_and_size_errors_as_usage_errors() {
    for (pattern, expected) in [
        ("(", "error: unclosed group"),
        (
            r"(?:\w{1000}){1000}",
            "Compiled regex exceeds size limit of",
        ),
    ] {
        let error = regex::RegexBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
        scrubbed_command()
            .args(["--root", "fixtures/sessions", "search", "--regex", pattern])
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains(error));
    }
}

#[test]
fn search_reads_a_leading_dash_in_the_regex_after_equals() {
    scrubbed_command()
        .args(["--root", "fixtures/sessions", "search", "--regex=-x"])
        .assert()
        .success()
        .stderr("")
        .stdout(predicate::str::starts_with(
            "No matches in user, assistant.\n",
        ));
}

#[test]
fn search_requires_one_query_option() {
    scrubbed_command()
        .args(["--root", "fixtures/sessions", "search"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains(concat!(
            "the following required arguments were not provided:\n",
            "  <--keyword <WORDS>|--regex <PATTERN>>\n"
        )));
}

#[test]
fn search_rejects_empty_and_whitespace_keywords() {
    for keyword in ["", "  \t  ", "\u{2003}", "\u{3000}"] {
        scrubbed_command()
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
    let rutter::cli::Command::Search {
        keyword: Some(rutter::query::Query::Keyword(keyword)),
        ..
    } = cli.command
    else {
        panic!("expected search command");
    };
    assert_eq!(keyword.as_slice(), ["foo", "école"]);
}

#[test]
fn search_rejects_zero_limit() {
    scrubbed_command()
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
        scrubbed_command().args(args).assert().success();
    }
}

#[test]
fn search_defaults_to_twenty_hits() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from(["rutter", "search", "--keyword", "hello"]).unwrap();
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
        scrubbed_command()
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
        let scope = ScopeArgs {
            nested,
            ..Default::default()
        }
        .resolve(Harness::Pi, std::path::Path::new("/work"), &|_| None)
        .unwrap();
        assert_eq!(scope.nested, nested);
    }
}

#[test]
fn scope_defaults_to_all_sessions_without_an_active_id() {
    use std::path::Path;
    let scope = ScopeArgs::default()
        .resolve(Harness::Pi, Path::new("/work"), &|_| None)
        .unwrap();
    assert!(!scope.nested);
    assert!(matches!(scope.target, rutter::scope::Target::All));
    assert!(scope.exclude_projects.is_empty());
    assert!(scope.active.is_empty());
    assert!(scope.active_file.is_none());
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
        let env = |key: &str| match key {
            "PI_SESSION_ID" => active.map(Into::into),
            _ => None,
        };
        let scope = ScopeArgs {
            include_active: include,
            ..Default::default()
        }
        .resolve(Harness::Pi, Path::new("/work"), &env)
        .unwrap();
        assert_eq!(
            scope.active,
            expected.into_iter().map(str::to_owned).collect::<Vec<_>>()
        );
    }
}

#[test]
fn scope_resolves_projects_and_preserves_session_ids() {
    use rutter::scope::Target;
    use std::path::Path;
    let cwd = Path::new("/work");
    let project = ScopeArgs {
        project: Some("./project".into()),
        ..Default::default()
    }
    .resolve(Harness::Pi, cwd, &|_| None)
    .unwrap();
    let Target::Project(project) = project.target else {
        panic!("expected project")
    };
    assert_eq!(project.path(), Path::new("/work/project"));
    assert!(project.matches("--work-project--"));
    let session = ScopeArgs {
        session: Some(" id ".into()),
        ..Default::default()
    }
    .resolve(Harness::Pi, cwd, &|_| None)
    .unwrap();
    assert!(matches!(session.target, Target::Session(id) if id == " id "));
}

#[test]
fn project_and_session_options_conflict() {
    scrubbed_command()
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
        scrubbed_command()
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
            scrubbed_command()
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
fn search_help_names_both_query_options() {
    scrubbed_command()
        .args(["search", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Usage: rutter search [OPTIONS] <--keyword <WORDS>|--regex <PATTERN>>",
        ))
        .stdout(predicate::str::contains(
            "Match the original block text, ignoring case unless the pattern uses (?-i)",
        ));
}

#[test]
fn search_help_names_scope_options_and_their_values() {
    scrubbed_command()
        .args(["search", "--help"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("--project <PATH>")
                .and(predicate::str::contains("--exclude-project <PATH>"))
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
        crate::scrubbed_command()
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
}

#[test]
fn root_option_names_the_session_root_and_dir_is_not_an_option() {
    scrubbed_command()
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
    scrubbed_command()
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
    let mut child = common::scrubbed_std_command()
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
        scrubbed_command()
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
        scrubbed_command()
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
        let mut command = scrubbed_command();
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
        scrubbed_command()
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
fn kinds_option_sets_the_searched_kinds_and_include_is_not_an_option() {
    scrubbed_command()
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
    scrubbed_command()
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
        .stderr("invalid --kinds kind 'nonsense'; valid names: user, assistant, thinking, tool_call, tool_result, custom_message, error, all\n");
    scrubbed_command()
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
    scrubbed_command()
        .args(["search", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "user, assistant, thinking, tool_call, tool_result, custom_message, error, or all for every kind but error",
        ))
        .stdout(predicate::str::contains(
            "replacing the default user,assistant",
        ));
}

#[test]
fn tools_help_lists_tool_filters_and_scope_options() {
    let output = scrubbed_command()
        .args(["tools", "--help"])
        .assert()
        .success()
        .stderr("");
    let help = std::str::from_utf8(&output.get_output().stdout).unwrap();
    for text in [
        "Usage: rutter tools [OPTIONS]",
        "List tool calls and their outcomes, newest first",
        "--errors",
        "Only show calls the harness marked as failed",
        "--tool <PATTERN>",
        "* matches any run of characters and ? matches one character",
        "--call <REGEX>",
        "Match the call text (tool name, space, arguments as JSON), ignoring case unless the pattern uses (?-i)",
        "--result <REGEX>",
        "Match any result block, ignoring case unless the pattern uses (?-i)",
        "--full",
        "Print the complete arguments and result instead of snippets",
        "--limit <LIMIT>",
        "[default: 20]",
        "--project <PATH>",
        "--exclude-project <PATH>",
        "--session <SESSION_ID>",
        "--include-active",
        "--nested",
        "--since <TIME>",
        "--until <TIME>",
    ] {
        assert!(help.contains(text), "{text:?} missing from help: {help}");
    }
    for removed in ["--keyword", "--regex"] {
        assert!(!help.contains(removed), "{removed:?} still in help: {help}");
    }
}

#[test]
fn tools_rejects_the_removed_text_filter_options() {
    for option in ["--keyword", "--regex"] {
        scrubbed_command()
            .args(["--root", "fixtures/tools/pi", "tools", option, "stale"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains(format!(
                "unexpected argument '{option}' found"
            )));
    }
}

#[test]
fn tools_reports_regex_usage_errors_without_stdout_for_either_filter() {
    for option in ["--call", "--result"] {
        for (regex, message) in [
            ("(", "error: unclosed group"),
            ("x*", "regex must not match empty text"),
            ("", "regex must not match empty text"),
        ] {
            scrubbed_command()
                .args(["--root", "fixtures/tools/pi", "tools", option, regex])
                .assert()
                .code(2)
                .stdout("")
                .stderr(predicate::str::contains(message));
        }
    }
}

#[test]
fn tools_rejects_project_with_a_session_directory() {
    for args in [
        [
            "--session-dir",
            "fixtures/tools/pi/--Users-me-proj-tools--",
            "tools",
            "--project",
            "/work",
        ],
        [
            "tools",
            "--project",
            "/work",
            "--session-dir",
            "fixtures/tools/pi/--Users-me-proj-tools--",
        ],
    ] {
        scrubbed_command().args(args).assert().code(2).stdout("")
            .stderr("the argument '--project <PATH>' cannot be used with '--session-dir <SESSION_DIR>'\n");
    }
    scrubbed_command()
        .env(
            "PI_CODING_AGENT_SESSION_DIR",
            "fixtures/tools/pi/--Users-me-proj-tools--",
        )
        .args(["tools", "--project", "/work"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(
            "--project cannot be used when PI_CODING_AGENT_SESSION_DIR names a session directory\n",
        );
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
