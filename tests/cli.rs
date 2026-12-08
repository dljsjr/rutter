use clap::error::ErrorKind;
use rutter::cli::{Cli, ScopeArgs};
use rutter::error::UsageError;
use rutter::harness::Harness;

mod common;

use common::{assert_runtime_error, assert_usage_error, json_document, scrubbed_command};

const SESSION_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";

fn parse(args: &[&str]) -> Cli {
    use clap::Parser;
    Cli::try_parse_from(std::iter::once("rutter").chain(args.iter().copied())).unwrap()
}

fn parse_error(args: &[&str]) -> ErrorKind {
    use clap::Parser;
    match Cli::try_parse_from(std::iter::once("rutter").chain(args.iter().copied())) {
        Ok(_) => panic!("{args:?} parsed without an error"),
        Err(error) => error.kind(),
    }
}

/// Requires a parse error of this kind, and a usage error from the binary.
fn assert_parse_error(args: &[&str], kind: ErrorKind) {
    assert_eq!(parse_error(args), kind, "{args:?}");
    assert_usage_error(scrubbed_command().args(args));
}

/// Requires a value that rutter's own value parser refuses with this error,
/// and a usage error from the binary.
fn assert_value_error(args: &[&str], expected: &UsageError) {
    use clap::Parser;
    use std::error::Error as _;
    let error = match Cli::try_parse_from(std::iter::once("rutter").chain(args.iter().copied())) {
        Ok(_) => panic!("{args:?} parsed without an error"),
        Err(error) => error,
    };
    assert_eq!(error.kind(), ErrorKind::ValueValidation, "{args:?}");
    assert_eq!(
        error
            .source()
            .and_then(|source| source.downcast_ref::<UsageError>()),
        Some(expected),
        "{args:?}"
    );
    assert_usage_error(scrubbed_command().args(args));
}

/// The error of `Cli::source` for the arguments in an environment that holds
/// only these variables.
fn source_error(args: &[&str], variables: &[(&str, &str)]) -> UsageError {
    let source = parse(args).source(&|name| {
        variables
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| std::ffi::OsString::from(value))
    });
    match source {
        Ok(source) => panic!("{args:?} gave the source {source:?}"),
        Err(error) => error,
    }
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn version_flags_print_the_package_version() {
    let version = format!("rutter {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        let output = scrubbed_command().arg(flag).assert().success().stderr("");
        assert_eq!(output.get_output().stdout, version.as_bytes());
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
    assert_parse_error(
        &["--root", "fixtures/sessions", "sessions", "--format", "xml"],
        ErrorKind::InvalidValue,
    );
}

#[test]
fn pi_binary_uses_home_for_the_default_root() {
    let home = tempfile::tempdir().unwrap();
    assert_runtime_error(scrubbed_command().env("HOME", home.path()).arg("sessions"));
    copy_dir(
        std::path::Path::new("fixtures/sessions"),
        &home.path().join(".pi/agent/sessions"),
    );
    let document = json_document(scrubbed_command().env("HOME", home.path()).arg("sessions"));
    assert_eq!(document["scope"]["sessions"], 2);
    assert_eq!(document["scope"]["harness"], "pi");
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
            let mut command = scrubbed_command();
            command.args(["--root", "fixtures/sessions"]);
            if explicit {
                command.args(["--harness", "pi"]);
            }
            json_document(command.args(&args))
        };
        assert_eq!(run(true), run(false), "{args:?}");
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
    let mut command = scrubbed_command();
    command
        .env("HOME", home.path())
        .env(
            "PI_CODING_AGENT_SESSION_DIR",
            "fixtures/sessions/--Users-me-proj-a--",
        )
        .args(["search", "--keyword", "garden"]);
    let document = json_document(&mut command);
    assert_eq!(document["scope"]["sessions"], 1);
    assert_eq!(document["scope"]["harness"], "pi");
    assert_eq!(document["total"], 4);
    for hit in document["hits"].as_array().unwrap() {
        assert_eq!(hit["session_id"], SESSION_A);
    }
}

#[test]
fn project_with_the_pi_session_directory_variable_is_a_usage_error() {
    let home = tempfile::tempdir().unwrap();
    let flat = home.path().join("flat");
    let variables = [
        ("HOME", home.path().to_str().unwrap()),
        ("PI_CODING_AGENT_SESSION_DIR", flat.to_str().unwrap()),
    ];
    for args in [
        ["sessions", "--project", "/work"].as_slice(),
        ["search", "--keyword", "garden", "--project", "/work"].as_slice(),
    ] {
        let args = [["--harness", "pi"].as_slice(), args].concat();
        assert!(
            matches!(
                source_error(&args, &variables),
                UsageError::ConflictsWithSessionDirVariable {
                    option: "--project"
                }
            ),
            "{args:?}"
        );
        let mut command = scrubbed_command();
        command.envs(variables).args(&args);
        assert_usage_error(&mut command);
    }
}

#[test]
fn explicit_root_allows_project_with_the_session_directory_variable() {
    let home = tempfile::tempdir().unwrap();
    let mut command = scrubbed_command();
    command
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
        ]);
    let document = json_document(&mut command);
    assert_eq!(document["scope"]["sessions"], 1);
    assert_eq!(document["scope"]["harness"], "pi");
    assert_eq!(document["scope"]["project"], "/Users/me/proj-a");
}

#[test]
fn root_has_no_default_value_for_help_to_print() {
    use clap::CommandFactory;
    let command = Cli::command();
    let root = command
        .get_arguments()
        .find(|argument| argument.get_id() == "root")
        .unwrap();
    assert!(root.get_default_values().is_empty());
}

#[test]
fn unknown_harness_is_a_usage_error() {
    assert_parse_error(
        &["--harness", "unknown", "sessions"],
        ErrorKind::InvalidValue,
    );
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
    let document = json_document(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "show",
        SESSION_A,
        "--around",
        "a5",
    ]));
    assert_eq!(document["session_id"], SESSION_A);
    assert_eq!(document["anchor_id"], "a5");
    let entries = document["entries"].as_array().unwrap();
    let anchor = entries.iter().find(|entry| entry["id"] == "a5").unwrap();
    assert_eq!(anchor["timestamp"], "2026-01-01T09:00:05.000Z");
    for field in ["hits", "searched", "not_searched", "total"] {
        assert!(document.get(field).is_none(), "{field}");
    }
    for entry in entries {
        assert!(entry.get("score").is_none(), "{entry}");
    }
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
        selection,
        before,
        after,
        ..
    } = cli.command
    else {
        panic!("expected show command");
    };
    let rutter::cli::ShowTarget::Single(anchor) = selection.resolve(before, after).unwrap() else {
        panic!("expected single window");
    };
    assert_eq!(anchor.session_id, "aaaaaaaa-0000-4000-8000-000000000001");
    assert_eq!(anchor.entry_id, "a5");
    assert_eq!((before, after), (5, 5));
}

#[test]
fn show_rejects_empty_and_whitespace_ids_as_usage_errors() {
    for blank in ["", " \t\n", "\u{2003}"] {
        for (session, entry) in [(blank, "a5"), ("session", blank)] {
            assert_value_error(
                &[
                    "--root",
                    "fixtures/sessions",
                    "show",
                    session,
                    "--around",
                    entry,
                ],
                &UsageError::EmptyId {
                    value: blank.into(),
                },
            );
        }
    }
}

#[test]
fn show_requires_both_session_and_anchor_ids() {
    for (args, kind) in [
        (vec!["show"], ErrorKind::MissingRequiredArgument),
        (vec!["show", "session"], ErrorKind::MissingRequiredArgument),
        (
            vec!["show", "--around", "a5"],
            ErrorKind::MissingRequiredArgument,
        ),
        (vec!["show", "session", "--around"], ErrorKind::InvalidValue),
    ] {
        assert_parse_error(
            &[["--root", "fixtures/sessions"].as_slice(), &args].concat(),
            kind,
        );
    }
}

#[test]
fn show_at_requires_two_values_in_each_occurrence() {
    for (args, kind) in [
        (vec!["show", "--at"], ErrorKind::InvalidValue),
        (
            vec!["show", "--at", "session"],
            ErrorKind::WrongNumberOfValues,
        ),
        (
            vec!["show", "--at", "first", "entry", "--at", "second"],
            ErrorKind::WrongNumberOfValues,
        ),
        (
            vec!["show", "--at", "first", "--at", "second"],
            ErrorKind::WrongNumberOfValues,
        ),
    ] {
        assert_parse_error(&args, kind);
    }
}

#[test]
fn show_at_rejects_blank_ids_in_either_position() {
    for blank in ["", " \t\n", "\u{2003}"] {
        for (session, entry) in [(blank, "entry"), ("session", blank)] {
            assert_value_error(
                &["show", "--at", "first", "entry", "--at", session, entry],
                &UsageError::EmptyId {
                    value: blank.into(),
                },
            );
        }
    }
}

#[test]
fn show_at_conflicts_with_each_part_of_the_single_selector_in_both_orders() {
    let pair = ["--at", "batch-session", "batch-entry"];
    for single in [["session"].as_slice(), &["--around", "entry"]] {
        for (first, second) in [(single, pair.as_slice()), (&pair, single)] {
            assert_parse_error(
                &[["show"].as_slice(), first, second].concat(),
                ErrorKind::ArgumentConflict,
            );
        }
    }
}

fn assert_show_limit_error(args: &[&str], expected: UsageError) {
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("missing");
    let args = [
        ["--root", missing.to_str().unwrap(), "show"].as_slice(),
        args,
    ]
    .concat();
    let rutter::cli::Command::Show {
        selection,
        before,
        after,
        ..
    } = parse(&args).command
    else {
        panic!("expected show command");
    };
    assert_eq!(selection.resolve(before, after).err(), Some(expected));
    assert_usage_error(scrubbed_command().args(args));
}

#[test]
fn show_at_rejects_more_than_sixteen_pairs_before_session_reads() {
    assert_show_limit_error(
        &["--at", "session", "entry"].repeat(17),
        UsageError::TooManyShowAnchors {
            count: 17,
            maximum: 16,
        },
    );
}

#[test]
fn show_at_rejects_either_count_above_twenty_before_session_reads() {
    for option in ["--before", "--after"] {
        assert_show_limit_error(
            &["--at", "session", "entry", option, "21"],
            UsageError::ShowBatchCountTooHigh {
                option,
                count: 21,
                maximum: 20,
            },
        );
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
            assert_parse_error(
                &[
                    "--root",
                    "fixtures/sessions",
                    "show",
                    "session",
                    "--around",
                    "anchor",
                    &format!("{option}={value}"),
                ],
                ErrorKind::ValueValidation,
            );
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
fn show_accepts_repeated_comma_separated_kind_options() {
    let cli = parse(&[
        "show",
        "session",
        "--around",
        "anchor",
        "--kinds",
        "user,error",
        "--kinds",
        "thinking",
        "--exclude",
        "user,assistant",
        "--exclude",
        "tool_call",
    ]);
    let rutter::cli::Command::Show { kinds, exclude, .. } = cli.command else {
        panic!("expected show command");
    };
    assert_eq!(kinds, ["user", "error", "thinking"]);
    assert_eq!(exclude, ["user", "assistant", "tool_call"]);
}

#[test]
fn show_prints_every_kind_by_default_and_every_kind_but_error_for_all() {
    use rutter::block::Kind;
    for (options, expected) in [
        (&[][..], &Kind::SHOWN[..]),
        (&["--kinds", "all"][..], &Kind::ALL[..]),
    ] {
        let document = json_document(
            scrubbed_command()
                .args([
                    "--root",
                    "fixtures/sessions",
                    "show",
                    SESSION_A,
                    "--around",
                    "a5",
                ])
                .args(options),
        );
        assert_eq!(
            document["kinds"],
            serde_json::json!(expected),
            "{options:?}"
        );
    }
}

/// The error for an unknown kind name: `--kinds` also accepts `all`.
fn invalid_kind(option: &'static str, name: &str) -> UsageError {
    let mut valid: Vec<String> = [
        "user",
        "assistant",
        "thinking",
        "tool_call",
        "tool_result",
        "custom_message",
        "error",
    ]
    .map(String::from)
    .to_vec();
    if option == "--kinds" {
        valid.push("all".into());
    }
    UsageError::InvalidKind {
        option,
        name: name.into(),
        valid,
    }
}

#[test]
fn show_and_search_report_the_same_kind_usage_errors() {
    use rutter::cli::{Command, searched_kinds, shown_kinds};
    for (options, expected) in [
        (
            ["--kinds", "all,nonsense"].as_slice(),
            invalid_kind("--kinds", "nonsense"),
        ),
        (
            ["--exclude", "all"].as_slice(),
            invalid_kind("--exclude", "all"),
        ),
        (
            ["--kinds", "user", "--exclude", "user"].as_slice(),
            UsageError::NoKindSelected,
        ),
    ] {
        for command in [
            ["show", "missing", "--around", "missing"].as_slice(),
            ["search", "--keyword", "garden"].as_slice(),
        ] {
            let args = [command, options].concat();
            let error = match parse(&args).command {
                Command::Show { kinds, exclude, .. } => shown_kinds(&kinds, &exclude),
                Command::Search { kinds, exclude, .. } => searched_kinds(&kinds, &exclude),
                _ => panic!("expected show or search"),
            }
            .unwrap_err();
            assert_eq!(error, expected, "{args:?}");
            assert_usage_error(
                scrubbed_command()
                    .args(["--root", "fixtures/sessions", "--format", "json"])
                    .args(&args),
            );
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
    assert_value_error(
        &["--root", "fixtures/sessions", "sessions", "--limit", "0"],
        &UsageError::InvalidLimit { value: "0".into() },
    );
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
        | rutter::cli::Command::Sessions { scope, .. }
        | rutter::cli::Command::Tools { scope, .. } => scope,
        _ => panic!("expected scoped command"),
    }
}

#[test]
fn scoped_commands_parse_every_scope_option() {
    use std::path::{Path, PathBuf};
    for command in ["search", "sessions", "tools"] {
        let scope = parsed_scope(
            command,
            &[
                "--project",
                "./project",
                "--exclude-project",
                "/private",
                "--exclude-project",
                "/scratch/*",
                "--include-active",
                "--nested",
                "--since",
                "2026-01-02",
                "--until",
                "2026-01-03",
            ],
        );
        assert_eq!(scope.project.as_deref(), Some(Path::new("./project")));
        assert_eq!(
            scope.exclude_project,
            [PathBuf::from("/private"), PathBuf::from("/scratch/*")]
        );
        assert!(scope.include_active);
        assert!(scope.nested);
        assert_eq!(scope.since.as_deref(), Some("2026-01-02"));
        assert_eq!(scope.until.as_deref(), Some("2026-01-03"));
        assert_eq!(
            parsed_scope(command, &["--session", "id"])
                .session
                .as_deref(),
            Some("id")
        );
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
fn nested_search_reports_nested_sessions_in_its_scope() {
    let document = json_document(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "search",
        "--keyword",
        "harbor",
        "--nested",
    ]));
    assert_eq!(document["scope"]["nested"], true);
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
    assert_parse_error(
        &[
            "--root",
            "fixtures/sessions",
            "sessions",
            "--project",
            "/project",
            "--session",
            "id",
        ],
        ErrorKind::ArgumentConflict,
    );
}

#[test]
fn exclude_project_conflicts_with_session_for_all_scoped_commands() {
    for args in [
        &["sessions"][..],
        &["search", "--keyword", "harbor"],
        &["tools"],
    ] {
        assert_parse_error(
            &[
                ["--root", "fixtures/sessions"].as_slice(),
                args,
                &["--exclude-project", "/private/*", "--session", "id"],
            ]
            .concat(),
            ErrorKind::ArgumentConflict,
        );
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
        assert!(
            matches!(
                source_error(&args, &[]),
                UsageError::ConflictsWithSessionDir {
                    option: "--project"
                }
            ),
            "{args:?}"
        );
        assert_usage_error(scrubbed_command().args(args));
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
                let mut arguments = vec!["--harness", harness];
                if before_command {
                    arguments.extend(["--session-dir", path]);
                }
                arguments.extend(args.iter().chain(&options));
                if !before_command {
                    arguments.extend(["--session-dir", path]);
                }
                assert!(
                    matches!(
                        source_error(&arguments, &[]),
                        UsageError::ConflictsWithSessionDir {
                            option: "--exclude-project"
                        }
                    ),
                    "{arguments:?}"
                );
                assert_usage_error(scrubbed_command().args(&arguments));
            }
        }
        let arguments = [args, &options].concat();
        let variables = [("PI_CODING_AGENT_SESSION_DIR", path)];
        assert!(
            matches!(
                source_error(&arguments, &variables),
                UsageError::ConflictsWithSessionDirVariable {
                    option: "--exclude-project"
                }
            ),
            "{arguments:?}"
        );
        assert_usage_error(scrubbed_command().envs(variables).args(&arguments));
    }
}

#[test]
fn sessions_invalid_since_is_a_usage_error() {
    assert_eq!(
        rutter::time::since("7d", &jiff::tz::TimeZone::UTC),
        Err(UsageError::InvalidTime {
            option: "--since",
            value: "7d".into()
        })
    );
    assert_usage_error(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "sessions",
        "--since",
        "7d",
    ]));
}

#[test]
fn sessions_rejects_blank_session_and_empty_project_values() {
    for value in ["", " \t\n", "\u{2003}"] {
        assert_value_error(
            &[
                "--root",
                "fixtures/sessions",
                "sessions",
                "--session",
                value,
            ],
            &UsageError::EmptyId {
                value: value.into(),
            },
        );
    }
    assert_parse_error(
        &["--root", "fixtures/sessions", "sessions", "--project", ""],
        ErrorKind::InvalidValue,
    );
}

#[test]
fn sessions_invalid_until_is_a_usage_error() {
    assert_eq!(
        rutter::time::until("7d", &jiff::tz::TimeZone::UTC),
        Err(UsageError::InvalidTime {
            option: "--until",
            value: "7d".into()
        })
    );
    assert_usage_error(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "sessions",
        "--until",
        "7d",
    ]));
}

#[test]
fn search_is_a_visible_subcommand() {
    use clap::CommandFactory;
    let command = Cli::command();
    let search = command.find_subcommand("search").unwrap();
    assert!(!search.is_hide_set());
}

#[test]
fn search_accepts_a_regex_without_a_keyword() {
    let document = json_document(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "search",
        "--regex",
        "harb[ou]r",
    ]));
    assert_eq!(document["total"], 3);
    assert_eq!(
        document["searched"],
        serde_json::json!(["user", "assistant"])
    );
}

#[test]
fn search_parses_boolean_into_a_typed_query() {
    let cli = parse(&["search", "--keyword-expr", "GARDEN"]);
    let rutter::cli::Command::Search {
        keyword: None,
        keyword_expr: Some(rutter::query::Query::Boolean(query)),
        regex: None,
        semantic: None,
        ..
    } = cli.command
    else {
        panic!("expected only a Boolean query");
    };
    assert_eq!(query.atoms().len(), 1);
    assert_eq!(query.atoms()[0].text(), "garden");
}

#[test]
fn boolean_search_matches_a_normalized_phrase_in_a_group_and_excludes_a_phrase() {
    let document = json_document(scrubbed_command().args([
        "--harness",
        "pi",
        "--root",
        "fixtures/sessions",
        "search",
        r#"--keyword-expr=(garden OR "ＱＵＩＥＴ PATH") AND NOT "GARDEN LANTERN""#,
    ]));
    assert_eq!(document["total"], 4);
    let mut ids: Vec<_> = document["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["entry_id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, ["a1", "a2", "a4", "b5"]);
}

#[test]
fn search_rejects_any_combination_of_query_options() {
    let search = ["--root", "fixtures/sessions", "search"];
    let selectors = [
        ["--keyword", "harbor"],
        ["--keyword-expr", "harbor OR coast"],
        ["--regex", "harb[ou]r"],
        ["--semantic", "What was at the coast?"],
    ];
    for first in selectors {
        for second in selectors.into_iter().filter(|second| *second != first) {
            assert_parse_error(
                &[&search[..], &first, &second].concat(),
                ErrorKind::ArgumentConflict,
            );
        }
    }
    assert_parse_error(
        &[&search[..], &selectors.concat()].concat(),
        ErrorKind::ArgumentConflict,
    );
}

#[test]
fn search_reports_regex_syntax_and_size_errors_as_usage_errors() {
    let build = |pattern| {
        regex::RegexBuilder::new(pattern)
            .case_insensitive(true)
            .build()
    };
    let syntax = "(";
    assert!(matches!(build(syntax), Err(regex::Error::Syntax(_))));
    let size = r"(?:\w{1000}){1000}";
    assert!(matches!(build(size), Err(regex::Error::CompiledTooBig(_))));
    assert!(matches!(
        rutter::query::parse_regex(syntax),
        Err(UsageError::InvalidRegex { pattern, source: regex::Error::Syntax(_) }) if pattern == syntax
    ));
    assert!(matches!(
        rutter::query::parse_regex(size),
        Err(UsageError::InvalidRegex { pattern, source: regex::Error::CompiledTooBig(_) }) if pattern == size
    ));
    for pattern in [syntax, size] {
        assert_parse_error(
            &["--root", "fixtures/sessions", "search", "--regex", pattern],
            ErrorKind::ValueValidation,
        );
    }
}

#[test]
fn search_reads_a_leading_dash_in_the_regex_after_equals() {
    let document = json_document(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "search",
        "--regex=-x",
    ]));
    assert_eq!(document["total"], 0);
    assert_eq!(
        document["searched"],
        serde_json::json!(["user", "assistant"])
    );
}

#[test]
fn search_requires_one_query_option() {
    assert_parse_error(
        &["--root", "fixtures/sessions", "search"],
        ErrorKind::MissingRequiredArgument,
    );
}

#[test]
fn search_rejects_malformed_boolean_queries_with_the_reason_and_byte_position() {
    use rutter::error::BooleanError;

    for (expr, position, reason) in [
        ("", 0, BooleanError::ExpectedOperand),
        ("harbor coast", 7, BooleanError::ExpectedOperator),
        ("harbor AND", 10, BooleanError::ExpectedOperand),
        (
            r#""harbor\q""#,
            7,
            BooleanError::InvalidEscape { found: 'q' },
        ),
    ] {
        assert_value_error(
            &[
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword-expr",
                expr,
            ],
            &UsageError::InvalidBoolean { position, reason },
        );
    }
}

#[test]
fn search_rejects_empty_and_whitespace_keywords() {
    for keyword in ["", "  \t  ", "\u{2003}", "\u{3000}"] {
        assert_value_error(
            &[
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                keyword,
            ],
            &UsageError::NoKeywordTerm {
                keyword: keyword.into(),
            },
        );
    }
}

#[test]
fn search_rejects_blank_semantic_queries_before_model_setup() {
    for query in ["", "  \t  ", "\u{2003}"] {
        assert_parse_error(&["search", "--semantic", query], ErrorKind::ValueValidation);
    }
}

#[test]
fn semantic_search_reports_unavailable_local_model_as_a_runtime_error() {
    let directory = tempfile::tempdir().unwrap();
    assert_runtime_error(
        scrubbed_command()
            .env("RUTTER_BLINK_MODEL_DIR", directory.path())
            .args([
                "--root",
                "fixtures/sessions",
                "search",
                "--semantic",
                "Where was the harbor?",
            ]),
    );
}

#[test]
fn exact_search_and_tool_filters_ignore_the_model_directory() {
    let directory = tempfile::tempdir().unwrap();
    for args in [
        &["search", "--keyword", "harbor"][..],
        &["search", "--keyword-expr", "harbor OR coast"],
        &["search", "--regex", "harb[ou]r"],
        &["tools", "--call", "read"],
    ] {
        let document = json_document(
            scrubbed_command()
                .env("RUTTER_BLINK_MODEL_DIR", directory.path())
                .args(["--harness", "pi", "--root", "fixtures/sessions"])
                .args(args),
        );
        assert!(document["total"].as_u64().unwrap() > 0);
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
fn search_parses_uppercase_boolean_operators_as_literal_keyword_terms() {
    let cli = parse(&["search", "--keyword", "AND OR NOT"]);
    let rutter::cli::Command::Search {
        keyword: Some(rutter::query::Query::Keyword(keyword)),
        ..
    } = cli.command
    else {
        panic!("expected a keyword query");
    };
    assert_eq!(keyword.as_slice(), ["and", "or", "not"]);
}

#[test]
fn search_rejects_zero_limit() {
    assert_value_error(
        &[
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "hello",
            "--limit",
            "0",
        ],
        &UsageError::InvalidLimit { value: "0".into() },
    );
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
fn unknown_names_are_errors_that_name_the_option_and_the_kind() {
    for (include, exclude, option) in [
        (vec!["nonsense".into()], vec![], "--kinds"),
        (vec![], vec!["nonsense".into()], "--exclude"),
        (vec!["all".into(), "nonsense".into()], vec![], "--kinds"),
    ] {
        assert_eq!(
            rutter::cli::searched_kinds(&include, &exclude),
            Err(invalid_kind(option, "nonsense")),
            "{include:?} {exclude:?}"
        );
    }
}

#[test]
fn exclude_all_is_an_error() {
    assert_eq!(
        rutter::cli::searched_kinds(&[], &["all".into()]),
        Err(invalid_kind("--exclude", "all"))
    );
}

#[test]
fn empty_selection_is_an_error() {
    assert_eq!(
        rutter::cli::searched_kinds(&["user".into()], &["user".into()]),
        Err(UsageError::NoKindSelected)
    );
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
        assert_usage_error(
            scrubbed_command()
                .args([
                    "--root",
                    "fixtures/sessions",
                    "search",
                    "--keyword",
                    "garden",
                ])
                .args(args),
        );
    }
}

#[test]
fn a_project_pattern_too_large_to_compile_names_the_option_and_fails_at_run_time() {
    use std::path::PathBuf;
    let pattern = PathBuf::from(format!("/work/{}", "?".repeat(50_000)));
    for (project, exclude_project, option) in [
        (Some(pattern.clone()), vec![], "--project"),
        (None, vec![pattern.clone()], "--exclude-project"),
    ] {
        let error = ScopeArgs {
            project,
            exclude_project,
            ..Default::default()
        }
        .resolve(Harness::Pi, std::path::Path::new("/work"), &|_| None)
        .unwrap_err();
        assert!(
            matches!(
                &error,
                rutter::error::Error::InvalidProjectPattern {
                    option: given,
                    pattern: refused,
                    source: regex::Error::CompiledTooBig(_),
                } if *given == option && *refused == pattern
            ),
            "{error:?}"
        );
        assert_runtime_error(scrubbed_command().args([
            "--root",
            "fixtures/sessions",
            "sessions",
            option,
            pattern.to_str().unwrap(),
        ]));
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
    assert_parse_error(
        &[
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
            "--project",
            "/Users/me/proj-b",
            "--session",
            SESSION_A,
        ],
        ErrorKind::ArgumentConflict,
    );
}

#[test]
fn search_rejects_blank_session_and_empty_project_values() {
    for (option, value, kind) in [
        ("--session", "", ErrorKind::ValueValidation),
        ("--session", " \t\n", ErrorKind::ValueValidation),
        ("--session", "\u{2003}", ErrorKind::ValueValidation),
        ("--project", "", ErrorKind::InvalidValue),
    ] {
        assert_parse_error(
            &[
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                "harbor",
                option,
                value,
            ],
            kind,
        );
    }
}

#[test]
fn invalid_time_options_are_usage_errors() {
    let zone = jiff::tz::TimeZone::get("America/Chicago").unwrap();
    for (option, parse) in [
        (
            "--since",
            rutter::time::since as fn(&str, &jiff::tz::TimeZone) -> _,
        ),
        ("--until", rutter::time::until),
    ] {
        for value in ["", "7d", "2026-01-01T09:00:00", "2026-02-30"] {
            assert_eq!(
                parse(value, &zone),
                Err(UsageError::InvalidTime {
                    option,
                    value: value.into()
                }),
                "{option} {value:?}"
            );
            assert_usage_error(scrubbed_command().env("TZ", "America/Chicago").args([
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                "harbor",
                option,
                value,
            ]));
        }
    }
}

mod session_dir {
    use assert_cmd::Command;
    use rutter::error::UsageError;

    use crate::common::{assert_usage_error, json_document};

    const PROJECT_B: &str = "fixtures/sessions/--Users-me-proj-b--";
    const SESSION_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

    fn rutter() -> Command {
        crate::scrubbed_command()
    }

    fn entry_ids(document: &serde_json::Value) -> Vec<&str> {
        document["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["id"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn search_reads_session_files_directly_inside_the_directory() {
        let document = json_document(rutter().args([
            "--session-dir",
            PROJECT_B,
            "search",
            "--keyword",
            "harbor",
        ]));
        assert_eq!(document["scope"]["sessions"], 1);
        assert_eq!(document["scope"]["harness"], "pi");
        assert_eq!(document["total"], 2);
    }

    #[test]
    fn show_reads_the_session_from_the_directory_without_deeper_files() {
        let document = json_document(rutter().args([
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
        ]));
        assert_eq!(document["session_id"], SESSION_B);
        assert_eq!(entry_ids(&document), ["b4", "b5", "b6"]);
    }

    #[test]
    fn root_and_session_dir_together_are_a_usage_error() {
        crate::assert_parse_error(
            &[
                "--root",
                "fixtures/sessions",
                "--session-dir",
                PROJECT_B,
                "search",
                "--keyword",
                "harbor",
            ],
            clap::error::ErrorKind::ArgumentConflict,
        );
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
            assert!(
                matches!(
                    crate::source_error(&args, &[]),
                    UsageError::ConflictsWithSessionDir {
                        option: "--project"
                    }
                ),
                "{args:?}"
            );
            assert_usage_error(rutter().args(args));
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
        let document = json_document(rutter().arg("--session-dir").arg(dir.path()).args([
            "search",
            "--keyword",
            "zebra",
        ]));
        assert_eq!(document["total"], 1);
        assert_eq!(document["hits"][0]["session_id"], "real");
        assert_eq!(document["hits"][0]["snippet"], "zebra kept");
        assert_eq!(document["scope"]["sessions"], 1);
        assert_eq!(document["scope"]["harness"], "pi");
        assert_eq!(document["scope"]["project"], serde_json::Value::Null);
    }

    #[test]
    fn missing_and_empty_directories_are_runtime_errors() {
        let parent = tempfile::tempdir().unwrap();
        let missing = parent.path().join("missing");
        let empty = parent.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        for dir in [missing, empty] {
            crate::assert_runtime_error(rutter().arg("--session-dir").arg(&dir).args([
                "search",
                "--keyword",
                "zebra",
            ]));
        }
    }

    #[test]
    fn session_option_narrows_a_session_directory() {
        let document = json_document(
            rutter()
                .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
                .args(["--session", SESSION_B]),
        );
        assert_eq!(document["scope"]["sessions"], 1);
        assert_eq!(document["scope"]["session"], SESSION_B);
        crate::assert_runtime_error(
            rutter()
                .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
                .args(["--session", "nope"]),
        );
    }

    #[test]
    fn time_bounds_apply_in_a_session_directory() {
        let document = json_document(
            rutter()
                .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
                .args(["--since", "2999-01-01"]),
        );
        assert_eq!(document["total"], 0);
        assert_eq!(
            document["searched"],
            serde_json::json!(["user", "assistant"])
        );
    }

    #[test]
    fn the_active_session_is_left_out_of_a_session_directory_unless_included() {
        let run = |extra: &[&str]| {
            json_document(
                rutter()
                    .env("PI_SESSION_ID", SESSION_B)
                    .args(["--session-dir", PROJECT_B, "search", "--keyword", "harbor"])
                    .args(extra),
            )
        };
        let excluded = run(&[]);
        assert_eq!(excluded["scope"]["sessions"], 0);
        assert_eq!(excluded["scope"]["active_excluded"], true);
        let included = run(&["--include-active"]);
        assert_eq!(included["scope"]["sessions"], 1);
        assert_eq!(included["scope"]["harness"], "pi");
        assert_eq!(included["scope"]["active_excluded"], false);
    }

    #[test]
    fn session_dir_is_accepted_before_and_after_the_subcommand() {
        for args in [
            ["--session-dir", PROJECT_B, "search", "--keyword", "harbor"],
            ["search", "--keyword", "harbor", "--session-dir", PROJECT_B],
        ] {
            let document = json_document(rutter().args(args));
            assert_eq!(document["scope"]["sessions"], 1);
            assert_eq!(document["scope"]["harness"], "pi");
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
    fn show_fails_when_the_session_has_no_file() {
        for option in ["--root", "--session-dir"] {
            crate::assert_runtime_error(
                rutter().args([option, PROJECT_B, "show", "nope", "--around", "b5"]),
            );
        }
    }
}

#[test]
fn root_option_names_the_session_root_and_dir_is_not_an_option() {
    let document = json_document(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "search",
        "--keyword",
        "harbor",
    ]));
    assert_eq!(document["scope"]["sessions"], 2);
    assert_eq!(document["scope"]["harness"], "pi");
    assert_parse_error(
        &[
            "--dir",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
        ],
        ErrorKind::UnknownArgument,
    );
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
        let document = json_document(scrubbed_command().env("HOME", "/Users/me/proj-a").args([
            "--harness",
            harness,
            "--root",
            root,
            "sessions",
            "--project=~",
        ]));
        assert_eq!(document["scope"]["sessions"], 1, "{harness}");
        assert_eq!(document["scope"]["harness"], harness);
        assert_eq!(
            document["scope"]["project"], "/Users/me/proj-a",
            "{harness}"
        );
    }
}

#[test]
fn project_expands_a_leading_tilde_slash_before_resolving_parent_components() {
    for (harness, root) in [
        ("pi", "fixtures/sessions"),
        ("claude-code", "fixtures/claude-code/projects"),
    ] {
        let document = json_document(scrubbed_command().env("HOME", "/Users/me").args([
            "--harness",
            harness,
            "--root",
            root,
            "search",
            "--keyword",
            "harbor",
            "--project=~/other/../proj-a",
        ]));
        assert_eq!(document["scope"]["sessions"], 1, "{harness}");
        assert_eq!(document["scope"]["harness"], harness);
        assert_eq!(
            document["scope"]["project"], "/Users/me/proj-a",
            "{harness}"
        );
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
        let document = json_document(command.args(["--root", root, "sessions"]));
        assert_eq!(document["scope"]["sessions"], 2, "{agent:?}");
        assert_eq!(document["scope"]["harness"], harness, "{agent:?}");
    }
}

#[test]
fn explicit_harness_wins_over_the_caller() {
    for (agent, harness, root) in [
        ("claude-code_test", "pi", "fixtures/sessions"),
        ("sandpiper", "claude-code", "fixtures/claude-code/projects"),
    ] {
        let document = json_document(scrubbed_command().env("AI_AGENT", agent).args([
            "--harness",
            harness,
            "--root",
            root,
            "sessions",
        ]));
        assert_eq!(document["scope"]["sessions"], 2, "{agent}");
        assert_eq!(document["scope"]["harness"], harness, "{agent}");
    }
}

#[test]
fn kinds_option_sets_the_searched_kinds_and_include_is_not_an_option() {
    let search = [
        "--root",
        "fixtures/sessions",
        "search",
        "--keyword",
        "beacon",
    ];
    let document = json_document(
        scrubbed_command()
            .args(search)
            .args(["--kinds", "tool_result"]),
    );
    assert_eq!(document["total"], 2);
    assert_eq!(document["searched"], serde_json::json!(["tool_result"]));
    assert_eq!(
        rutter::cli::searched_kinds(&["nonsense".into()], &[]),
        Err(invalid_kind("--kinds", "nonsense"))
    );
    assert_usage_error(
        scrubbed_command()
            .args(search)
            .args(["--kinds", "nonsense"]),
    );
    assert_parse_error(
        &[search.as_slice(), &["--include", "tool_result"]].concat(),
        ErrorKind::UnknownArgument,
    );
}

#[test]
fn tools_parses_its_filters_and_their_defaults() {
    let rutter::cli::Command::Tools {
        errors,
        tool,
        call,
        result,
        full,
        limit,
        ..
    } = parse(&["tools"]).command
    else {
        panic!("expected tools command");
    };
    assert!(!errors && !full);
    assert!(tool.is_none() && call.is_none() && result.is_none());
    assert_eq!(limit, 20);
    let rutter::cli::Command::Tools {
        errors,
        tool,
        call,
        result,
        full,
        limit,
        ..
    } = parse(&[
        "tools", "--errors", "--tool", "ba?h", "--call", "rm -rf", "--result", "denied", "--full",
        "--limit", "3",
    ])
    .command
    else {
        panic!("expected tools command");
    };
    assert!(errors && full);
    assert!(tool.is_some());
    assert_eq!(call.as_ref().map(regex::Regex::as_str), Some("rm -rf"));
    assert_eq!(result.as_ref().map(regex::Regex::as_str), Some("denied"));
    assert_eq!(limit, 3);
}

#[test]
fn tools_rejects_the_removed_text_filter_options() {
    for option in ["--keyword", "--regex"] {
        assert_parse_error(
            &["--root", "fixtures/tools/pi", "tools", option, "stale"],
            ErrorKind::UnknownArgument,
        );
    }
}

#[test]
fn tools_reports_regex_usage_errors_without_stdout_for_either_filter() {
    for option in ["--call", "--result"] {
        for regex in ["(", "x*", ""] {
            let error = rutter::query::parse_regex(regex).unwrap_err();
            let pattern = match &error {
                UsageError::InvalidRegex { pattern, .. } if regex == "(" => pattern,
                UsageError::RegexMatchesEmpty { pattern } if regex != "(" => pattern,
                _ => panic!("{regex:?}: {error:?}"),
            };
            assert_eq!(pattern, regex);
            assert_parse_error(
                &["--root", "fixtures/tools/pi", "tools", option, regex],
                ErrorKind::ValueValidation,
            );
        }
    }
}

#[test]
fn tools_rejects_project_with_a_session_directory() {
    const TOOLS: &str = "fixtures/tools/pi/--Users-me-proj-tools--";
    for args in [
        ["--session-dir", TOOLS, "tools", "--project", "/work"],
        ["tools", "--project", "/work", "--session-dir", TOOLS],
    ] {
        assert!(
            matches!(
                source_error(&args, &[]),
                UsageError::ConflictsWithSessionDir {
                    option: "--project"
                }
            ),
            "{args:?}"
        );
        assert_usage_error(scrubbed_command().args(args));
    }
    let args = ["tools", "--project", "/work"];
    let variables = [("PI_CODING_AGENT_SESSION_DIR", TOOLS)];
    assert!(matches!(
        source_error(&args, &variables),
        UsageError::ConflictsWithSessionDirVariable {
            option: "--project"
        }
    ));
    assert_usage_error(scrubbed_command().envs(variables).args(args));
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
