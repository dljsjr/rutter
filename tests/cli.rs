use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn show_prints_context_without_search_output() {
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args([
            "--dir",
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
        "--dir",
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
            Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
                .args([
                    "--dir",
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
        Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
            .args(["--dir", "fixtures/sessions"])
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
            "--dir",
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
            Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
                .args([
                    "--dir",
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
fn show_accepts_dir_before_and_after_subcommand() {
    use clap::Parser;
    for args in [
        [
            "rutter",
            "--dir",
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
            "--dir",
            "fixtures/sessions",
        ],
    ] {
        let cli = rutter::cli::Cli::try_parse_from(args).unwrap();
        assert_eq!(cli.dir, std::path::Path::new("fixtures/sessions"));
        assert!(matches!(cli.command, rutter::cli::Command::Show { .. }));
    }
}

#[test]
fn show_help_lists_required_ids_and_window_options() {
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args(["--dir", "fixtures/sessions", "show", "--help"])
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
fn help_lists_search() {
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("search"));
}

#[test]
fn search_requires_keyword() {
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args(["--dir", "fixtures/sessions", "search"])
        .assert()
        .code(2);
}

#[test]
fn search_rejects_empty_and_whitespace_keywords() {
    for keyword in ["", "  \t  ", "\u{2003}", "\u{3000}"] {
        Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
            .args(["--dir", "fixtures/sessions", "search", "--keyword", keyword])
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
        "--dir",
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
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args([
            "--dir",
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
fn search_accepts_dir_before_and_after_subcommand() {
    for args in [
        ["--dir", "fixtures/sessions", "search", "--keyword", "hello"],
        ["search", "--keyword", "hello", "--dir", "fixtures/sessions"],
    ] {
        Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
            .args(args)
            .assert()
            .success();
    }
}

#[test]
fn search_defaults_to_home_session_directory_and_twenty_hits() {
    use clap::Parser;
    let cli = rutter::cli::Cli::try_parse_from(["rutter", "search", "--keyword", "hello"]).unwrap();
    assert_eq!(
        cli.dir,
        std::path::PathBuf::from(std::env::var_os("HOME").unwrap())
            .join(".sandpiper/agent/sessions")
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
        "--include",
        "user,assistant",
        "--include",
        "thinking",
        "--exclude",
        "user,assistant",
        "--exclude",
        "tool_call",
    ])
    .unwrap();
    let rutter::cli::Command::Search {
        include, exclude, ..
    } = cli.command
    else {
        panic!("expected search command");
    };
    assert_eq!(include, ["user", "assistant", "thinking"]);
    assert_eq!(exclude, ["user", "assistant", "tool_call"]);
}

#[test]
fn invalid_kind_selections_exit_with_usage_error() {
    for args in [
        vec!["--include", "nonsense"],
        vec!["--exclude", "all"],
        vec!["--include", "user", "--exclude", "user"],
    ] {
        Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
            .args([
                "--dir",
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
fn scope_defaults_to_all_sessions_without_an_active_id() {
    use std::path::Path;
    assert_eq!(
        rutter::cli::scope(None, None, false, None, Path::new("/work")),
        rutter::scope::Scope {
            target: rutter::scope::Target::All,
            active: None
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
            None,
            None,
            include,
            active.map(str::to_owned),
            Path::new("/work"),
        );
        assert_eq!(scope.active.as_deref(), expected);
    }
}

#[test]
fn scope_resolves_projects_and_preserves_session_ids() {
    use rutter::scope::{Project, Target};
    use std::path::Path;
    let cwd = Path::new("/work");
    assert_eq!(
        rutter::cli::scope(Some(Path::new("./project")), None, false, None, cwd).target,
        Target::Project(Project::resolve(Path::new("project"), cwd))
    );
    assert_eq!(
        rutter::cli::scope(None, Some(" id ".into()), false, None, cwd).target,
        Target::Session(" id ".into())
    );
}

#[test]
fn project_and_session_options_conflict() {
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args([
            "--dir",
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
        Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
            .args([
                "--dir",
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
            Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
                .env("TZ", "America/Chicago")
                .args([
                    "--dir",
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
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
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
