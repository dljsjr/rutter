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
