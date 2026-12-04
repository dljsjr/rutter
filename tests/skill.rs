use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::Parser;
use clap::error::ErrorKind;
use rutter::cli::{Cli, Command, InstallArgs, SkillCommand};
use rutter::error::{Error, UsageError};
use rutter::format::Format;
use rutter::skill::{Installation, Outcome, install, render_document};

mod common;

use common::{assert_usage_error, json_document, scrubbed_command, toon_document};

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

const MANIFEST: &str = ".rutter-skill.json";

fn skill_tree() -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = tree(Path::new("skills/rutter"));
    let manifest = expected_manifest(&files, env!("CARGO_PKG_VERSION"));
    let bytes = format!(
        r#"{{"version":{},"files":{}}}"#,
        manifest["version"], manifest["files"]
    );
    files.insert(MANIFEST.into(), bytes.into_bytes());
    files
}

fn file_hash(bytes: &[u8]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u128;
    for &byte in bytes {
        hash = ((hash ^ u128::from(byte)) * 1_099_511_628_211) % (1 << 64);
    }
    format!("{hash:016x}")
}

fn expected_manifest(files: &BTreeMap<PathBuf, Vec<u8>>, version: &str) -> serde_json::Value {
    let hashes: BTreeMap<_, _> = files
        .iter()
        .map(|(path, bytes)| {
            let name = path
                .iter()
                .map(|part| part.to_str().unwrap())
                .collect::<Vec<_>>()
                .join("/");
            (name, file_hash(bytes))
        })
        .collect();
    serde_json::json!({"version": version, "files": hashes})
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
fn a_fresh_install_writes_the_skill_files_and_a_manifest_with_every_file_hash() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    assert_eq!(
        install_one(&destination, false),
        [installation(&destination, Outcome::Installed)]
    );
    assert_eq!(tree(&destination), skill_tree());
}

#[test]
fn the_json_install_document_reports_each_folder_and_outcome() {
    let sandbox = Sandbox::new();
    let agents = sandbox.path("work/.agents/skills/rutter");
    let claude = sandbox.path("work/.claude/skills/rutter");
    let args = ["--agent", "agents", "--agent", "claude-code"];
    write_old_skill(&claude, &[("SKILL.md", b"An older skill.\n")]);
    let document = |agents_outcome, claude_outcome| {
        serde_json::json!({
            "schema_version": 1,
            "installations": [
                {"destination": agents, "outcome": agents_outcome},
                {"destination": claude, "outcome": claude_outcome},
            ],
        })
    };
    assert_eq!(
        json_document(&mut sandbox.install(&args)),
        document("installed", "updated")
    );
    assert_eq!(
        json_document(&mut sandbox.install(&args)),
        document("unchanged", "unchanged")
    );
    std::fs::write(claude.join("SKILL.md"), "A changed skill.\n").unwrap();
    let mut command = sandbox.install(&args);
    assert_eq!(
        json_document(command.arg("--force")),
        document("unchanged", "replaced")
    );
}

#[test]
fn the_toon_install_document_reports_an_updated_folder() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("work/.agents/skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    assert_eq!(
        toon_document(&mut sandbox.install(&["--agent", "agents"])),
        serde_json::json!({
            "schema_version": 1,
            "installations": [{"destination": destination, "outcome": "updated"}],
        })
    );
}

#[test]
fn the_install_report_names_each_folder_with_its_outcome() {
    let report = rutter::skill::render(&sample_installations());
    insta::assert_snapshot!(marked_end(report));
}

#[test]
fn the_json_install_document_keeps_its_schema() {
    let report = render_document(Format::Json, &sample_installations()).unwrap();
    insta::assert_snapshot!("install_json", marked_end(report));
}

#[test]
fn the_toon_install_document_keeps_its_schema() {
    let report = render_document(Format::Toon, &sample_installations()).unwrap();
    insta::assert_snapshot!("install_toon", marked_end(report));
}

fn sample_installations() -> [Installation; 4] {
    [
        installation(Path::new("/work/.claude/skills/rutter"), Outcome::Installed),
        installation(Path::new("/work/.agents/skills/rutter"), Outcome::Replaced),
        installation(Path::new("/home/.agents/skills/rutter"), Outcome::Unchanged),
        installation(Path::new("/home/.claude/skills/rutter"), Outcome::Updated),
    ]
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
fn second_install_reports_the_folder_unchanged_and_leaves_its_files_in_place() {
    let sandbox = Sandbox::new();
    let dir = sandbox.path("skills");
    let destination = dir.join("rutter");
    let args = ["--dir", dir.to_str().unwrap()];
    sandbox.install(&args).assert().success();
    let manifest = destination.join(MANIFEST);
    let installed_at = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(86400);
    std::fs::File::options()
        .write(true)
        .open(&manifest)
        .unwrap()
        .set_modified(installed_at)
        .unwrap();
    assert_eq!(
        install_one(&destination, false),
        [installation(&destination, Outcome::Unchanged)]
    );
    assert_eq!(tree(&destination), skill_tree());
    assert_eq!(
        std::fs::metadata(manifest).unwrap().modified().unwrap(),
        installed_at
    );
}

fn write_old_skill(destination: &Path, files: &[(&str, &[u8])]) {
    let files = files
        .iter()
        .map(|&(name, bytes)| {
            let path = destination.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
            (PathBuf::from(name), bytes.to_vec())
        })
        .collect();
    let manifest = expected_manifest(&files, "0.1.0");
    std::fs::write(
        destination.join(MANIFEST),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
}

#[test]
fn an_unmodified_older_skill_is_updated_without_force() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    assert_eq!(
        install_one(&destination, false),
        [installation(&destination, Outcome::Updated)]
    );
    assert_eq!(tree(&destination), skill_tree());
}

#[test]
fn identical_skill_files_with_an_older_manifest_version_are_updated() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    install_one(&destination, false);
    let path = destination.join(MANIFEST);
    let manifest = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        path,
        manifest.replacen(env!("CARGO_PKG_VERSION"), "0.1.0", 1),
    )
    .unwrap();
    assert_updated(&destination);
}

#[test]
fn updating_an_older_skill_removes_a_reference_listed_only_in_its_manifest() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(
        &destination,
        &[
            ("SKILL.md", b"An older skill.\n"),
            ("references/retired.md", b"A retired reference.\n"),
        ],
    );
    assert_updated(&destination);
}

#[test]
fn a_list_with_the_manifest_fields_does_not_mark_an_older_skill_unmodified() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    let manifest = serde_json::json!(["0.1.0", {"SKILL.md": file_hash(b"An older skill.\n")}]);
    std::fs::write(
        destination.join(MANIFEST),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    assert_force_required(&destination);
}

#[test]
fn a_manifest_with_an_unknown_field_does_not_mark_an_older_skill_unmodified() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    edit_manifest(&destination, |manifest| {
        manifest["unrecognized"] = true.into()
    });
    assert_force_required(&destination);
}

#[test]
fn a_folder_with_an_invalid_manifest_and_other_content_requires_force() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    std::fs::write(destination.join(MANIFEST), b"{not JSON}").unwrap();
    assert_force_required(&destination);
}

#[test]
fn the_exact_skill_with_a_manifest_that_has_an_invalid_hash_is_updated() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    install_one(&destination, false);
    edit_manifest(&destination, |manifest| {
        manifest["files"]["SKILL.md"] = "not a hash".into();
    });
    assert_updated(&destination);
}

fn edit_manifest(destination: &Path, edit: impl FnOnce(&mut serde_json::Value)) {
    let path = destination.join(MANIFEST);
    let mut manifest = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    edit(&mut manifest);
    std::fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
}

#[test]
fn the_exact_skill_with_a_manifest_listing_an_absolute_path_is_updated() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    install_one(&destination, false);
    edit_manifest(&destination, |manifest| {
        let files = manifest["files"].as_object_mut().unwrap();
        let hash = files.remove("SKILL.md").unwrap();
        files.insert("/SKILL.md".into(), hash);
    });
    assert_updated(&destination);
}

#[cfg(unix)]
#[test]
fn the_exact_skill_with_an_unreadable_manifest_is_updated() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    install_one(&destination, false);
    let path = destination.join(MANIFEST);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&path).is_ok() {
        eprintln!("skipped: this user can read files without read permission, as root can");
        return;
    }
    assert_updated(&destination);
}

#[test]
fn the_exact_skill_without_a_manifest_is_updated() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    install_one(&destination, false);
    std::fs::remove_file(destination.join(MANIFEST)).unwrap();
    assert_updated(&destination);
}

fn assert_updated(destination: &Path) {
    assert_eq!(
        install_one(destination, false),
        [installation(destination, Outcome::Updated)]
    );
    assert_eq!(tree(destination), skill_tree());
}

#[test]
fn changing_a_file_in_an_older_skill_requires_force() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    std::fs::write(destination.join("SKILL.md"), "A changed skill.\n").unwrap();
    assert_force_required(&destination);
}

fn assert_force_required(destination: &Path) {
    let before = tree(destination);
    assert_holds_other_files(&[destination.to_path_buf()], destination);
    assert_eq!(tree(destination), before);
    assert_eq!(
        install_one(destination, true),
        [installation(destination, Outcome::Replaced)]
    );
    assert_eq!(tree(destination), skill_tree());
}

#[test]
fn removing_a_file_from_an_older_skill_requires_force() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(
        &destination,
        &[
            ("SKILL.md", b"An older skill.\n"),
            ("references/pi.md", b"Former pi reference.\n"),
        ],
    );
    std::fs::remove_file(destination.join("references/pi.md")).unwrap();
    assert_force_required(&destination);
}

#[test]
fn adding_a_file_to_an_older_skill_requires_force() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("skills/rutter");
    write_old_skill(&destination, &[("SKILL.md", b"An older skill.\n")]);
    std::fs::write(destination.join("notes.md"), "Personal notes.\n").unwrap();
    assert_force_required(&destination);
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
fn updating_a_symbolic_link_to_an_older_skill_leaves_its_target_alone() {
    let sandbox = Sandbox::new();
    let destination = sandbox.path("rutter");
    let target = sandbox.path("elsewhere");
    write_old_skill(&target, &[("SKILL.md", b"An older skill.\n")]);
    let before = tree(&target);
    std::os::unix::fs::symlink(&target, &destination).unwrap();
    assert_updated(&destination);
    assert!(!destination.is_symlink());
    assert_eq!(tree(&target), before);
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
fn a_refused_folder_stops_an_earlier_unmodified_folder_from_being_updated() {
    let sandbox = Sandbox::new();
    let older = sandbox.path("older");
    let other = sandbox.path("other");
    write_old_skill(&older, &[("SKILL.md", b"An older skill.\n")]);
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("notes.md"), "Personal notes.\n").unwrap();
    let before = tree(&older);
    assert_holds_other_files(&[older.clone(), other.clone()], &other);
    assert_eq!(tree(&older), before);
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
