use assert_cmd::Command;
use predicates::prelude::*;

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
        .arg("search")
        .assert()
        .code(2);
}

#[test]
fn search_rejects_empty_and_whitespace_keywords() {
    for keyword in ["", "  \t  "] {
        Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
            .args(["search", "--keyword", keyword])
            .assert()
            .code(2);
    }
}

#[test]
fn search_rejects_zero_limit() {
    Command::new(assert_cmd::cargo::cargo_bin!("rutter"))
        .args(["search", "--keyword", "hello", "--limit", "0"])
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
    let rutter::cli::Command::Search { limit, .. } = cli.command;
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
    } = cli.command;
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
