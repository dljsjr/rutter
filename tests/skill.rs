use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::Parser;
use clap::error::ErrorKind;
use rutter::cli::{Cli, Command, InstallArgs, SkillCommand};
use rutter::error::{Error, UsageError};
use rutter::skill::{Installation, Outcome, install};

mod common;

use common::{assert_usage_error, scrubbed_command};

#[test]
fn skill_prints_the_skill_file() {
    let skill = std::fs::read_to_string("skills/rutter/SKILL.md").unwrap();
    scrubbed_command()
        .arg("skill")
        .assert()
        .success()
        .stderr("")
        .stdout(skill);
}

fn reference_files() -> Vec<(String, String)> {
    let mut files: Vec<_> = std::fs::read_dir("skills/rutter/references")
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    files.sort();
    files
}

#[test]
fn reference_without_a_name_lists_the_reference_files() {
    let names: String = reference_files()
        .into_iter()
        .map(|(name, _)| name + "\n")
        .collect();
    assert!(!names.is_empty());
    scrubbed_command()
        .args(["skill", "--reference"])
        .assert()
        .success()
        .stderr("")
        .stdout(names);
}

#[test]
fn reference_with_a_name_prints_that_reference_file() {
    for (name, text) in reference_files() {
        scrubbed_command()
            .args(["skill", "--reference", &name])
            .assert()
            .success()
            .stderr("")
            .stdout(text);
    }
}

#[test]
fn unknown_reference_is_a_usage_error_that_lists_the_valid_names() {
    assert_eq!(
        rutter::skill::reference("nowhere"),
        Err(UsageError::UnknownReference {
            name: "nowhere".into(),
            valid: reference_files()
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
        })
    );
    let error = Cli::try_parse_from(["rutter", "skill", "--reference", "nowhere"])
        .err()
        .unwrap();
    assert_eq!(error.kind(), ErrorKind::ValueValidation);
    assert_usage_error(scrubbed_command().args(["skill", "--reference", "nowhere"]));
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                directories.push(path);
            } else {
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                files.insert(relative, std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

fn skill_tree() -> BTreeMap<PathBuf, Vec<u8>> {
    tree(Path::new("skills/rutter"))
}

struct Sandbox {
    _directory: tempfile::TempDir,
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("work")).unwrap();
        Self {
            _directory: directory,
            root,
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn install(&self, args: &[&str]) -> assert_cmd::Command {
        self.install_in("work", args)
    }

    fn install_in(&self, cwd: &str, args: &[&str]) -> assert_cmd::Command {
        let cwd = self.path(cwd);
        std::fs::create_dir_all(&cwd).unwrap();
        let mut command = scrubbed_command();
        command
            .current_dir(cwd)
            .env("HOME", self.path("home"))
            .args(["skill", "install"])
            .args(args);
        command
    }
}

/// Requires a successful install: nothing on standard error and a report on
/// standard output.
fn assert_installs(command: &mut assert_cmd::Command) {
    let output = command.assert().success().stderr("");
    assert!(
        !output.get_output().stdout.is_empty(),
        "an install reports each folder"
    );
}

/// Requires a failed install: exit status 1, nothing on standard output and a
/// message on standard error.
fn assert_refused(command: &mut assert_cmd::Command) {
    let output = command.assert().code(1).stdout("");
    assert!(
        !output.get_output().stderr.is_empty(),
        "a failed install explains itself on standard error"
    );
}

/// Requires the install of these folders to refuse the one that holds other
/// files, and to write nothing.
fn assert_holds_other_files(destinations: &[PathBuf], refused: &Path) {
    let error = install(destinations, false).unwrap_err();
    assert!(
        matches!(&error, Error::HoldsOtherFiles { destination } if destination == refused),
        "{error:?}"
    );
}

fn installation(destination: &Path, outcome: Outcome) -> Installation {
    Installation {
        destination: destination.to_path_buf(),
        outcome,
    }
}

fn install_one(destination: &Path, force: bool) -> Vec<Installation> {
    install(&[destination.to_path_buf()], force).unwrap()
}

fn install_args(args: &[&str]) -> InstallArgs {
    let cli = Cli::try_parse_from([&["rutter", "skill", "install"], args].concat()).unwrap();
    match cli.command {
        Command::Skill {
            action: Some(SkillCommand::Install(args)),
            ..
        } => args,
        _ => panic!("not an install: {args:?}"),
    }
}

#[test]
fn install_into_a_new_folder_writes_the_skill_files_and_reports_them_installed() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    assert_eq!(
        install_one(&destination, false),
        [installation(&destination, Outcome::Installed)]
    );
    assert_eq!(tree(&destination), skill_tree());
}

#[test]
fn the_install_report_names_each_folder_with_its_outcome() {
    let report = rutter::skill::render(&[
        installation(Path::new("/work/.claude/skills/rutter"), Outcome::Installed),
        installation(Path::new("/work/.agents/skills/rutter"), Outcome::Replaced),
        installation(Path::new("/home/.agents/skills/rutter"), Outcome::Unchanged),
    ]);
    insta::assert_snapshot!(marked_end(report));
}

// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

#[test]
fn install_with_dir_writes_the_skill_files_into_a_rutter_folder() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    assert_installs(&mut sandbox.install(&["--dir", dir.to_str().unwrap()]));
    assert_eq!(tree(&dir.join("rutter")), skill_tree());
}

#[test]
fn second_install_reports_the_folder_unchanged() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    let args = ["--dir", dir.to_str().unwrap()];
    sandbox.install(&args).assert().success();
    assert_installs(&mut sandbox.install(&args));
    assert_eq!(tree(&destination), skill_tree());
    assert_eq!(
        install_one(&destination, false),
        [installation(&destination, Outcome::Unchanged)]
    );
    assert_eq!(tree(&destination), skill_tree());
}

#[test]
fn install_refuses_a_folder_with_a_changed_file_without_force() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    let args = ["--dir", dir.to_str().unwrap()];
    sandbox.install(&args).assert().success();
    std::fs::write(destination.join("SKILL.md"), "An older skill.\n").unwrap();
    let before = tree(&destination);
    assert_refused(&mut sandbox.install(&args));
    assert_holds_other_files(std::slice::from_ref(&destination), &destination);
    assert_eq!(tree(&destination), before);
}

#[test]
fn install_refuses_a_folder_with_an_extra_file_without_force() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    let args = ["--dir", dir.to_str().unwrap()];
    sandbox.install(&args).assert().success();
    std::fs::write(
        destination.join("references/old.md"),
        "A stale reference.\n",
    )
    .unwrap();
    let before = tree(&destination);
    assert_refused(&mut sandbox.install(&args));
    assert_holds_other_files(std::slice::from_ref(&destination), &destination);
    assert_eq!(tree(&destination), before);
}

#[test]
fn force_replaces_a_different_folder_and_removes_stale_files() {
    let make_stale = |destination: &Path| {
        std::fs::write(destination.join("SKILL.md"), "An older skill.\n").unwrap();
        std::fs::create_dir_all(destination.join("scripts")).unwrap();
        std::fs::write(destination.join("scripts/old.sh"), "echo old\n").unwrap();
    };
    for flag in ["--force", "-f"] {
        assert!(install_args(&[flag]).force, "{flag}");
        let sandbox = Sandbox::new();
        let dir = sandbox.path("skills");
        let destination = dir.join("rutter");
        sandbox
            .install(&["--dir", dir.to_str().unwrap()])
            .assert()
            .success();
        make_stale(&destination);
        assert_installs(&mut sandbox.install(&["--dir", dir.to_str().unwrap(), flag]));
        assert_eq!(tree(&destination), skill_tree());
        assert!(!destination.join("scripts").exists());
        make_stale(&destination);
        assert_eq!(
            install_one(&destination, true),
            [installation(&destination, Outcome::Replaced)]
        );
        assert_eq!(tree(&destination), skill_tree());
        assert!(!destination.join("scripts").exists());
    }
}

#[test]
fn install_leaves_the_files_beside_the_rutter_folder_alone() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    std::fs::create_dir_all(dir.join("other")).unwrap();
    std::fs::write(dir.join("other/SKILL.md"), "Another skill.\n").unwrap();
    std::fs::write(dir.join("notes.txt"), "Notes.\n").unwrap();
    std::fs::create_dir_all(dir.join("rutter")).unwrap();
    std::fs::write(dir.join("rutter/SKILL.md"), "An older skill.\n").unwrap();
    sandbox
        .install(&["--dir", dir.to_str().unwrap(), "--force"])
        .assert()
        .success();
    let mut expected: BTreeMap<PathBuf, Vec<u8>> = skill_tree()
        .into_iter()
        .map(|(path, text)| (Path::new("rutter").join(path), text))
        .collect();
    expected.insert("other/SKILL.md".into(), b"Another skill.\n".to_vec());
    expected.insert("notes.txt".into(), b"Notes.\n".to_vec());
    assert_eq!(tree(&dir), expected);
}

#[test]
fn a_file_in_place_of_the_rutter_folder_counts_as_other_files() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&destination, "Not a folder.\n").unwrap();
    assert_refused(&mut sandbox.install(&["--dir", dir.to_str().unwrap()]));
    assert_holds_other_files(std::slice::from_ref(&destination), &destination);
    assert_eq!(std::fs::read(&destination).unwrap(), b"Not a folder.\n");
    assert_eq!(
        install_one(&destination, true),
        [installation(&destination, Outcome::Replaced)]
    );
    assert_eq!(tree(&destination), skill_tree());
}

#[cfg(unix)]
#[test]
fn force_replaces_a_symbolic_link_and_leaves_its_target_alone() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    let target = sandbox.path("elsewhere");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("SKILL.md"), "An older skill.\n").unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&target, &destination).unwrap();
    assert_eq!(
        install_one(&destination, true),
        [installation(&destination, Outcome::Replaced)]
    );
    assert!(!destination.is_symlink());
    assert_eq!(tree(&destination), skill_tree());
    assert_eq!(
        tree(&target),
        BTreeMap::from([("SKILL.md".into(), b"An older skill.\n".to_vec())])
    );
}

#[cfg(unix)]
#[test]
fn a_broken_symbolic_link_in_place_of_the_rutter_folder_counts_as_other_files() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(sandbox.path("missing"), &destination).unwrap();
    assert_refused(&mut sandbox.install(&["--dir", dir.to_str().unwrap()]));
    assert_holds_other_files(std::slice::from_ref(&destination), &destination);
    assert!(destination.is_symlink());
    assert_eq!(
        install_one(&destination, true),
        [installation(&destination, Outcome::Replaced)]
    );
    assert_eq!(tree(&destination), skill_tree());
    assert!(!sandbox.path("missing").exists());
}

#[test]
fn project_install_from_a_subdirectory_writes_into_the_repository_root() {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.path("work/repo/.git")).unwrap();
    let destination = sandbox.path("work/repo/.agents/skills/rutter");
    assert_installs(&mut sandbox.install_in("work/repo/src/deep", &[]));
    assert_eq!(tree(&destination), skill_tree());
}

#[test]
fn a_jj_folder_or_a_git_file_also_marks_the_repository_root() {
    for marker in ["jj", "git-file"] {
        let sandbox = Sandbox::new();
        let repo = sandbox.path("work/repo");
        match marker {
            "jj" => std::fs::create_dir_all(repo.join(".jj")).unwrap(),
            _ => {
                std::fs::create_dir_all(&repo).unwrap();
                std::fs::write(repo.join(".git"), "gitdir: /elsewhere\n").unwrap();
            }
        }
        let destination = repo.join(".agents/skills/rutter");
        assert_installs(&mut sandbox.install_in("work/repo/src", &[]));
        assert_eq!(tree(&destination), skill_tree(), "{marker}");
    }
}

#[test]
fn project_install_outside_a_repository_writes_into_the_current_directory() {
    let sandbox = Sandbox::new();
    assert!(
        sandbox
            .root
            .ancestors()
            .all(|directory| !directory.join(".git").exists() && !directory.join(".jj").exists())
    );
    let destination = sandbox.path("work/plain/.agents/skills/rutter");
    assert_installs(&mut sandbox.install_in("work/plain", &[]));
    assert_eq!(tree(&destination), skill_tree());
}

#[test]
fn global_install_writes_into_the_home_directory() {
    for flag in ["--global", "-g"] {
        let sandbox = Sandbox::new();
        std::fs::create_dir_all(sandbox.path("work/repo/.git")).unwrap();
        let destination = sandbox.path("home/.agents/skills/rutter");
        assert_installs(&mut sandbox.install_in("work/repo", &[flag]));
        assert_eq!(tree(&destination), skill_tree());
        assert!(!sandbox.path("work/repo/.agents").exists());
    }
}

#[test]
fn global_install_without_a_home_directory_fails() {
    for home in [None, Some("")] {
        let sandbox = Sandbox::new();
        let mut command = sandbox.install(&["--global"]);
        match home {
            Some(value) => command.env("HOME", value),
            None => command.env_remove("HOME"),
        };
        assert_refused(&mut command);
        assert_eq!(std::fs::read_dir(sandbox.path("work")).unwrap().count(), 0);
        let variables = |name: &str| (name == "HOME").then(|| home.map(OsString::from)).flatten();
        let error = install_args(&["--global"])
            .destinations(&sandbox.path("work"), &variables)
            .unwrap_err();
        assert!(matches!(error, Error::HomeNotSet), "{error:?}");
    }
}

#[test]
fn each_agent_layout_writes_into_its_own_skills_folder() {
    for (agent, folder) in [
        ("agents", ".agents/skills/rutter"),
        ("claude-code", ".claude/skills/rutter"),
    ] {
        for global in [false, true] {
            let sandbox = Sandbox::new();
            let mut args = vec!["--agent", agent];
            let base = if global {
                args.push("--global");
                "home"
            } else {
                "work"
            };
            let destination = sandbox.path(base).join(folder);
            assert_installs(&mut sandbox.install(&args));
            assert_eq!(tree(&destination), skill_tree(), "{agent} {global}");
        }
    }
}

#[test]
fn default_agent_follows_the_calling_harness() {
    for (caller, folder) in [
        (None, ".agents/skills/rutter"),
        (Some("pi"), ".agents/skills/rutter"),
        (Some("sandpiper"), ".agents/skills/rutter"),
        (Some("claude-code"), ".claude/skills/rutter"),
        (Some("claude-code_test_agent"), ".claude/skills/rutter"),
    ] {
        let sandbox = Sandbox::new();
        let mut command = sandbox.install(&[]);
        if let Some(caller) = caller {
            command.env("AI_AGENT", caller);
        }
        let destination = sandbox.path("work").join(folder);
        assert_installs(&mut command);
        assert_eq!(tree(&destination), skill_tree(), "{caller:?}");
    }
}

#[test]
fn a_codex_caller_installs_into_the_agents_folder_by_default() {
    for variables in [
        [("AI_AGENT", "codex"), ("CODEX_THREAD_ID", "")],
        [
            ("AI_AGENT", ""),
            ("CODEX_THREAD_ID", "01a00000-0000-7000-8000-000000000001"),
        ],
    ] {
        let sandbox = Sandbox::new();
        let destination = sandbox.path("work/.agents/skills/rutter");
        assert_installs(sandbox.install(&[]).envs(variables));
        assert_eq!(tree(&destination), skill_tree(), "{variables:?}");
    }
}

#[test]
fn several_agents_install_into_each_folder_once() {
    let sandbox = Sandbox::new();
    let work = sandbox.path("work");
    let agents = work.join(".agents/skills/rutter");
    let claude = work.join(".claude/skills/rutter");
    let args = [
        "--agent",
        "claude-code",
        "--agent",
        "agents",
        "--agent",
        "claude-code",
    ];
    let no_variables = |_: &str| None::<OsString>;
    assert_eq!(
        install_args(&args)
            .destinations(&work, &no_variables)
            .unwrap(),
        [claude.clone(), agents.clone()]
    );
    assert_installs(&mut sandbox.install(&args));
    assert_eq!(tree(&agents), skill_tree());
    assert_eq!(tree(&claude), skill_tree());
}

#[test]
fn dir_replaces_the_scope_and_the_layout() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    assert_installs(&mut sandbox.install(&[
        "--dir",
        dir.to_str().unwrap(),
        "--global",
        "--agent",
        "claude-code",
        "--agent",
        "agents",
    ]));
    assert_eq!(tree(&dir.join("rutter")), skill_tree());
    assert_eq!(std::fs::read_dir(sandbox.path("home")).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(sandbox.path("work")).unwrap().count(), 0);
}

#[test]
fn a_refused_folder_stops_the_install_before_any_folder_is_written() {
    let sandbox = Sandbox::new();
    let claude = sandbox.path("work/.claude/skills/rutter");
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::write(claude.join("SKILL.md"), "An older skill.\n").unwrap();
    assert_refused(&mut sandbox.install(&["--agent", "agents", "--agent", "claude-code"]));
    assert!(!sandbox.path("work/.agents").exists());
    let agents = sandbox.path("work/.agents/skills/rutter");
    assert_holds_other_files(&[agents, claude.clone()], &claude);
    assert!(!sandbox.path("work/.agents").exists());
}

#[test]
fn reference_cannot_be_given_with_install() {
    let sandbox = Sandbox::new();
    assert_usage_error(
        scrubbed_command()
            .current_dir(sandbox.path("work"))
            .env("HOME", sandbox.path("home"))
            .args(["skill", "--reference", "pi", "install"]),
    );
    assert_eq!(std::fs::read_dir(sandbox.path("work")).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_to_the_same_files_is_unchanged() {
    let sandbox = Sandbox::new();
    let agents = sandbox.path("work/.agents/skills/rutter");
    let claude = sandbox.path("work/.claude/skills/rutter");
    sandbox.install(&["--agent", "agents"]).assert().success();
    std::fs::create_dir_all(claude.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&agents, &claude).unwrap();
    assert_installs(&mut sandbox.install(&["--agent", "claude-code"]));
    assert!(claude.is_symlink());
    assert_eq!(
        install_one(&claude, false),
        [installation(&claude, Outcome::Unchanged)]
    );
    assert!(claude.is_symlink());
}
