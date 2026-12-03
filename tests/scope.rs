use rutter::harness::Harness;
use rutter::scope::{Location, SessionFile, Source, discover_nested as discover};
use std::fs;
use std::path::Path;

fn source(location: Location) -> Source {
    Source {
        harness: Harness::Pi,
        location,
    }
}

#[test]
fn claude_code_listing_keeps_underscores_in_session_ids() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/id_with_more.jsonl");
    let files = discover(&Source {
        harness: Harness::ClaudeCode,
        location: Location::Root(root.path().to_path_buf()),
    })
    .unwrap();
    assert_eq!(files[0].session_id, "id_with_more");
}

#[test]
fn projects_resolve_relative_paths_and_parent_components_for_each_harness() {
    for (harness, expected) in [
        (Harness::Pi, "--Users-me-b-c--"),
        (Harness::ClaudeCode, "-Users-me-b-c"),
    ] {
        let project = rutter::scope::Project::resolve(
            harness,
            Path::new("./a/../b/./c"),
            Path::new("/Users/me"),
            None,
        )
        .unwrap();
        assert_eq!(project.path(), Path::new("/Users/me/b/c"));
        assert!(project.matches(expected));
    }
}

#[test]
fn project_patterns_match_characters_and_treat_regex_metacharacters_as_literals() {
    let project = rutter::scope::Project::resolve(
        Harness::Pi,
        Path::new("./scratch.[x]+/?"),
        Path::new("/private"),
        None,
    )
    .unwrap();
    assert_eq!(project.path(), Path::new("/private/scratch.[x]+/?"));
    for dir in ["--private-scratch.[x]+-é--", "--private-scratch.[x]+-\n--"] {
        assert!(project.matches(dir), "{dir:?}");
    }
    for dir in [
        "--private-scratchAxx-é--",
        "--private-scratch.[x]+---",
        "--private-scratch.[x]+-éé--",
        "prefix--private-scratch.[x]+-é--",
        "--private-scratch.[x]+-é--suffix",
    ] {
        assert!(!project.matches(dir), "{dir:?}");
    }
}

#[test]
fn active_top_level_file_is_matched_by_canonical_path_and_takes_out_its_children() {
    use rutter::scope::{Scope, Target, select};
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/stamp_parent.jsonl");
    touch(root.path(), "project/stamp_parent/worker.jsonl");
    fs::write(
        root.path().join("project/stamp_parent/worker.jsonl"),
        r#"{"type":"session"}"#,
    )
    .unwrap();
    let scope = Scope {
        target: Target::All,
        exclude_projects: vec![],
        active: vec!["unrelated-header-id".into()],
        active_file: Some(root.path().join("project/./stamp_parent.jsonl")),
        nested: true,
    };
    let selection = select(
        Harness::Pi,
        discover(&source(Location::Root(root.path().to_path_buf()))).unwrap(),
        &scope,
    )
    .unwrap();
    assert!(selection.files.is_empty());
    assert!(selection.active_excluded);
}

#[test]
fn active_nested_file_excludes_itself_and_its_parent_but_keeps_siblings() {
    use rutter::scope::{Scope, Target, select};
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/stamp_parent.jsonl");
    for name in ["caller", "sibling"] {
        let relative = format!("project/stamp_parent/workers/{name}.jsonl");
        touch(root.path(), &relative);
        fs::write(root.path().join(relative), r#"{"type":"session"}"#).unwrap();
    }
    for nested in [false, true] {
        let scope = Scope {
            target: Target::All,
            exclude_projects: vec![],
            active: vec!["unrelated-header-id".into()],
            active_file: Some(
                root.path()
                    .join("project/stamp_parent/workers/caller.jsonl"),
            ),
            nested,
        };
        let source = source(Location::Root(root.path().to_path_buf()));
        let files = if nested {
            rutter::scope::discover_nested(&source)
        } else {
            rutter::scope::discover(&source)
        }
        .unwrap();
        let selection = select(Harness::Pi, files, &scope).unwrap();
        assert_eq!(
            selection
                .files
                .iter()
                .map(|file| file.session_id.as_str())
                .collect::<Vec<_>>(),
            if nested {
                vec!["parent/workers/sibling"]
            } else {
                vec![]
            }
        );
        assert!(selection.active_excluded);
    }
}

#[cfg(unix)]
#[test]
fn active_file_follows_symlinks_and_a_missing_file_excludes_nothing() {
    use rutter::scope::{Scope, Target, select};
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/stamp_parent.jsonl");
    let alias = root.path().join("caller-link");
    std::os::unix::fs::symlink(root.path().join("project/stamp_parent.jsonl"), &alias).unwrap();
    for (path, excluded) in [(alias, true), (root.path().join("missing"), false)] {
        let scope = Scope {
            target: Target::All,
            exclude_projects: vec![],
            active: vec![],
            active_file: Some(path),
            nested: false,
        };
        let selection = select(
            Harness::Pi,
            discover(&source(Location::Root(root.path().to_path_buf()))).unwrap(),
            &scope,
        )
        .unwrap();
        assert_eq!(selection.files.is_empty(), excluded);
        assert_eq!(selection.active_excluded, excluded);
    }
}

fn touch(root: &Path, relative: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "").unwrap();
}

#[test]
fn files_are_sorted_by_path_with_id_and_project_directory() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "b-dir/2026_two.jsonl");
    touch(root.path(), "a-dir/2026_one.jsonl");
    touch(root.path(), "a-dir/2025_zero.jsonl");
    let files = discover(&source(Location::Root(root.path().to_path_buf()))).unwrap();
    assert_eq!(
        files,
        vec![
            SessionFile {
                path: root.path().join("a-dir/2025_zero.jsonl"),
                session_id: "zero".into(),
                parent: None,
                project_dir: Some("a-dir".into())
            },
            SessionFile {
                path: root.path().join("a-dir/2026_one.jsonl"),
                session_id: "one".into(),
                parent: None,
                project_dir: Some("a-dir".into())
            },
            SessionFile {
                path: root.path().join("b-dir/2026_two.jsonl"),
                session_id: "two".into(),
                parent: None,
                project_dir: Some("b-dir".into())
            },
        ]
    );
}

#[test]
fn session_id_is_the_part_after_the_first_underscore() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "p/stamp_id_with_more.jsonl");
    assert_eq!(
        discover(&source(Location::Root(root.path().to_path_buf()))).unwrap()[0].session_id,
        "id_with_more"
    );
}

#[test]
fn session_id_is_the_whole_name_without_underscore() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "p/whole-name.jsonl");
    assert_eq!(
        discover(&source(Location::Root(root.path().to_path_buf()))).unwrap()[0].session_id,
        "whole-name"
    );
}

#[test]
fn deeper_files_and_other_extensions_are_left_out() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "p/keep.jsonl");
    touch(root.path(), "p/sub/deep.jsonl");
    touch(root.path(), "p/notes.txt");
    touch(root.path(), "top.jsonl");
    let files = discover(&source(Location::Root(root.path().to_path_buf()))).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].session_id, "keep");
}

#[test]
fn root_listing_adds_nested_sessions_with_parent_ids_and_projects_in_path_order() {
    for (harness, header) in [
        (Harness::Pi, r#"{"type":"session"}"#),
        (Harness::ClaudeCode, r#"{"sessionId":"ignored"}"#),
    ] {
        let root = tempfile::tempdir().unwrap();
        touch(root.path(), "project/stamp_parent.jsonl");
        touch(root.path(), "project/stamp_parent/worker_name.jsonl");
        let nested_path = root.path().join("project/stamp_parent/worker_name.jsonl");
        fs::write(&nested_path, header).unwrap();
        let files = discover(&Source {
            harness,
            location: Location::Root(root.path().to_path_buf()),
        })
        .unwrap();
        let parent_id = harness.session_id("stamp_parent");
        assert_eq!(
            files,
            [
                SessionFile {
                    path: nested_path,
                    session_id: format!("{parent_id}/worker_name"),
                    project_dir: Some("project".into()),
                    parent: Some(parent_id.clone()),
                },
                SessionFile {
                    path: root.path().join("project/stamp_parent.jsonl"),
                    session_id: parent_id,
                    project_dir: Some("project".into()),
                    parent: None,
                },
            ]
        );
    }
}

#[test]
fn nested_files_at_any_depth_belong_to_the_top_level_session_for_both_sources() {
    for (harness, header) in [
        (Harness::Pi, r#"{"type":"session"}"#),
        (Harness::ClaudeCode, r#"{"sessionId":"other"}"#),
    ] {
        let root = tempfile::tempdir().unwrap();
        touch(root.path(), "project/stamp_parent.jsonl");
        for relative in ["worker.jsonl", "worker/level_two/deeper.jsonl"] {
            let path = format!("project/stamp_parent/{relative}");
            touch(root.path(), &path);
            fs::write(
                root.path().join(path),
                format!("{header}\nnot json afterwards\n"),
            )
            .unwrap();
        }
        for location in [
            Location::Root(root.path().to_path_buf()),
            Location::SessionDir(root.path().join("project")),
        ] {
            let project = matches!(location, Location::Root(_)).then_some("project");
            let files = discover(&Source { harness, location }).unwrap();
            assert_eq!(files.len(), 3);
            let parent_id = harness.session_id("stamp_parent");
            let nested: Vec<_> = files.iter().filter(|file| file.parent.is_some()).collect();
            assert_eq!(
                nested
                    .iter()
                    .map(|file| file.session_id.as_str())
                    .collect::<Vec<_>>(),
                [
                    format!("{parent_id}/worker/level_two/deeper"),
                    format!("{parent_id}/worker"),
                ]
            );
            for file in nested {
                assert_eq!(file.parent.as_deref(), Some(parent_id.as_str()));
                assert_eq!(file.project_dir.as_deref(), project);
            }
            assert!(files.windows(2).all(|pair| pair[0].path < pair[1].path));
        }
    }
}

#[test]
fn nested_listing_ignores_non_sessions_other_extensions_and_unrelated_directories() {
    for (harness, header) in [
        (Harness::Pi, r#"{"type":"session"}"#),
        (Harness::ClaudeCode, r#"{"sessionId":"one"}"#),
    ] {
        let root = tempfile::tempdir().unwrap();
        touch(root.path(), "project/parent.jsonl");
        for (relative, content) in [
            ("parent/log.jsonl", "{\"type\":\"started\"}\n"),
            ("parent/invalid.jsonl", "not json\n"),
            ("parent/empty.jsonl", ""),
            ("parent/blank.jsonl", "\n"),
            (
                "parent/later.jsonl",
                "\n{\"sessionId\":\"one\",\"type\":\"session\"}\n",
            ),
            ("parent/notes.txt", header),
            ("unrelated/worker.jsonl", header),
        ] {
            let relative = format!("project/{relative}");
            touch(root.path(), &relative);
            fs::write(root.path().join(relative), content).unwrap();
        }
        for location in [
            Location::Root(root.path().to_path_buf()),
            Location::SessionDir(root.path().join("project")),
        ] {
            let files = discover(&Source { harness, location }).unwrap();
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].session_id, "parent");
        }
    }
}

#[cfg(unix)]
#[test]
fn nested_listing_does_not_follow_symlinked_session_or_descendant_directories() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("worker.jsonl"), r#"{"type":"session"}"#).unwrap();
    touch(root.path(), "project/linked.jsonl");
    touch(root.path(), "project/real.jsonl");
    fs::create_dir(root.path().join("project/real")).unwrap();
    symlink(outside.path(), root.path().join("project/linked")).unwrap();
    symlink(outside.path(), root.path().join("project/real/link")).unwrap();
    symlink(
        root.path().join("project/real"),
        root.path().join("project/real/cycle"),
    )
    .unwrap();
    for location in [
        Location::Root(root.path().to_path_buf()),
        Location::SessionDir(root.path().join("project")),
    ] {
        let files = discover(&source(location)).unwrap();
        assert_eq!(files.len(), 2);
        assert!(files.iter().all(|file| file.parent.is_none()));
    }
}

#[test]
fn unreadable_first_lines_are_not_sessions() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/parent.jsonl");
    touch(root.path(), "project/parent/bad.jsonl");
    fs::write(root.path().join("project/parent/bad.jsonl"), b"\xff\n").unwrap();
    let files = discover(&source(Location::Root(root.path().to_path_buf()))).unwrap();
    assert_eq!(files.len(), 1);
    assert!(files[0].parent.is_none());
}

#[cfg(unix)]
#[test]
fn unreadable_nested_files_do_not_affect_top_level_listing_for_both_sources() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/parent.jsonl");
    touch(root.path(), "project/parent/locked.jsonl");
    let path = root.path().join("project/parent/locked.jsonl");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    for location in [
        Location::Root(root.path().to_path_buf()),
        Location::SessionDir(root.path().join("project")),
    ] {
        let files = rutter::scope::list(&source(location)).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].session_id, "parent");
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

#[cfg(unix)]
#[test]
fn unreadable_nested_files_report_the_path_and_reason_on_one_line() {
    use std::os::unix::fs::PermissionsExt;
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        let root = tempfile::tempdir().unwrap();
        touch(root.path(), "project/parent.jsonl");
        touch(root.path(), "project/parent/locked.jsonl");
        let path = root.path().join("project/parent/locked.jsonl");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let Err(reason) = fs::File::open(&path) else {
            eprintln!("skipped: this user can read files without read permission, as root can");
            return;
        };
        for location in [
            Location::Root(root.path().to_path_buf()),
            Location::SessionDir(root.path().join("project")),
        ] {
            let error = rutter::scope::list_nested(&Source { harness, location }).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("cannot read {}: {reason}", path.display())
            );
        }
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn unreadable_directories_report_the_path_and_reason() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/parent.jsonl");
    touch(root.path(), "project/parent/locked/worker.jsonl");
    for relative in ["project/parent/locked", "project", ""] {
        let path = if relative.is_empty() {
            root.path().to_path_buf()
        } else {
            root.path().join(relative)
        };
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let Err(reason) = fs::read_dir(&path) else {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            eprintln!("skipped: this user can read files without read permission, as root can");
            return;
        };
        let error = rutter::scope::list_nested(&source(Location::Root(root.path().to_path_buf())))
            .unwrap_err();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            error.to_string(),
            format!("cannot read {}: {reason}", path.display())
        );
    }
}

#[test]
fn files_and_directories_removed_during_nested_listing_are_skipped() {
    for _ in 0..4 {
        let root = tempfile::tempdir().unwrap();
        touch(root.path(), "project/parent.jsonl");
        let nested = root.path().join("project/parent");
        for number in 0..2000 {
            let relative = if number < 1000 {
                format!("project/parent/{number}.jsonl")
            } else {
                format!("project/parent/{number}/worker.jsonl")
            };
            touch(root.path(), &relative);
            fs::write(root.path().join(relative), r#"{"type":"session"}"#).unwrap();
        }
        std::thread::scope(|threads| {
            threads.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(1));
                fs::remove_dir_all(&nested).unwrap();
            });
            rutter::scope::list_nested(&source(Location::Root(root.path().to_path_buf()))).unwrap();
        });
    }
}

#[test]
fn discover_still_requires_a_top_level_file_even_when_deeper_files_start_sessions() {
    let root = tempfile::tempdir().unwrap();
    touch(root.path(), "project/parent/worker.jsonl");
    fs::write(
        root.path().join("project/parent/worker.jsonl"),
        r#"{"type":"session"}"#,
    )
    .unwrap();
    for location in [
        Location::Root(root.path().to_path_buf()),
        Location::SessionDir(root.path().join("project")),
    ] {
        let source = source(location);
        assert!(rutter::scope::list(&source).unwrap().is_empty());
        assert_eq!(
            discover(&source).unwrap_err().to_string(),
            format!("no session files under {}", source.path().display())
        );
    }
}

#[test]
fn missing_root_fails_naming_the_root() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("missing");
    let error = discover(&source(Location::Root(root.clone())))
        .unwrap_err()
        .to_string();
    assert_eq!(error, format!("no session files under {}", root.display()));
}

#[test]
fn empty_root_fails_naming_the_root() {
    let root = tempfile::tempdir().unwrap();
    let error = discover(&source(Location::Root(root.path().to_path_buf())))
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        format!("no session files under {}", root.path().display())
    );
}

mod selection {
    use rutter::harness::Harness;
    use rutter::scope::{Project, Scope, SessionFile, Target, select};
    use std::path::{Path, PathBuf};

    fn file(project_dir: &str, id: &str) -> SessionFile {
        SessionFile {
            path: PathBuf::from(format!("/root/{project_dir}/2026_{id}.jsonl")),
            session_id: id.to_owned(),
            parent: None,
            project_dir: Some(project_dir.to_owned()),
        }
    }

    fn files() -> Vec<SessionFile> {
        vec![
            file("--a--", "s1"),
            file("--b--", "s2"),
            file("--a--", "s3"),
        ]
    }

    fn ids(files: &[SessionFile]) -> Vec<&str> {
        files.iter().map(|f| f.session_id.as_str()).collect()
    }

    fn project(path: &str) -> Project {
        Project::resolve(
            rutter::harness::Harness::Pi,
            Path::new(path),
            Path::new("/Users/me"),
            None,
        )
        .unwrap()
    }

    fn nested_file(project_dir: &str, parent: &str, name: &str) -> SessionFile {
        let mut nested = file(project_dir, &format!("{parent}/{name}"));
        nested.parent = Some(parent.into());
        nested
    }

    #[test]
    fn all_without_nested_selects_only_top_level_files() {
        let scope = Scope {
            target: Target::All,
            active: vec![],
            active_file: None,
            nested: false,
            exclude_projects: vec![],
        };
        let mut files = files();
        files.insert(1, nested_file("--a--", "s1", "worker"));
        let selection = select(Harness::Pi, files, &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s2", "s3"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn project_selection_adds_only_its_nested_files_when_requested() {
        for nested in [false, true] {
            let scope = Scope {
                target: Target::Project(project("/a")),
                exclude_projects: vec![],
                active: vec![],
                active_file: None,
                nested,
            };
            let files = vec![
                file("--a--", "s1"),
                nested_file("--a--", "s1", "worker"),
                file("--b--", "s2"),
                nested_file("--b--", "s2", "worker"),
                file("--a--", "s3"),
            ];
            let selection = select(Harness::Pi, files, &scope).unwrap();
            let expected = if nested {
                vec!["s1", "s1/worker", "s3"]
            } else {
                vec!["s1", "s3"]
            };
            assert_eq!(ids(&selection.files), expected);
            assert!(!selection.active_excluded);
        }
    }

    #[test]
    fn active_parents_and_their_nested_files_are_excluded_from_all_and_projects() {
        for target in [Target::All, Target::Project(project("/a"))] {
            let scope = Scope {
                target,
                exclude_projects: vec![],
                active: vec!["s1".into(), "s3".into(), "missing".into()],
                active_file: None,
                nested: true,
            };
            let files = vec![
                file("--a--", "s1"),
                nested_file("--a--", "s1", "worker"),
                nested_file("--a--", "s1", "workflow/worker"),
                file("--a--", "s2"),
                nested_file("--a--", "s2", "worker"),
                file("--a--", "s3"),
                nested_file("--a--", "s3", "worker"),
            ];
            let selection = select(Harness::Pi, files, &scope).unwrap();
            assert_eq!(ids(&selection.files), ["s2", "s2/worker"]);
            assert!(selection.active_excluded);
        }
    }

    #[test]
    fn a_top_level_session_target_adds_its_nested_files_only_when_requested_even_if_active() {
        for nested in [false, true] {
            let scope = Scope {
                target: Target::Session("s1".into()),
                exclude_projects: vec![],
                active: vec!["s1".into()],
                active_file: None,
                nested,
            };
            let files = vec![
                file("--a--", "s1"),
                nested_file("--a--", "s1", "worker"),
                nested_file("--a--", "s1", "workflow/worker"),
                file("--a--", "s10"),
                nested_file("--a--", "s10", "worker"),
            ];
            let selection = select(Harness::Pi, files, &scope).unwrap();
            let expected = if nested {
                vec!["s1", "s1/worker", "s1/workflow/worker"]
            } else {
                vec!["s1"]
            };
            assert_eq!(ids(&selection.files), expected);
            assert!(!selection.active_excluded);
        }
    }

    #[test]
    fn a_nested_session_target_matches_exactly_with_or_without_nested_even_if_active() {
        for nested in [false, true] {
            let scope = Scope {
                target: Target::Session("s1/worker".into()),
                exclude_projects: vec![],
                active: vec!["s1".into(), "s1/worker".into()],
                active_file: None,
                nested,
            };
            let files = vec![
                file("--a--", "s1"),
                nested_file("--a--", "s1", "worker"),
                nested_file("--a--", "s1", "worker/deep"),
            ];
            let selection = select(Harness::Pi, files, &scope).unwrap();
            assert_eq!(ids(&selection.files), ["s1/worker"]);
            assert!(!selection.active_excluded);
        }
    }

    #[test]
    fn all_with_nested_and_no_active_set_keeps_every_file_in_order() {
        let scope = Scope {
            target: Target::All,
            active: vec![],
            active_file: None,
            nested: true,
            exclude_projects: vec![],
        };
        let files = vec![
            file("--a--", "s1"),
            nested_file("--a--", "s1", "worker"),
            file("--b--", "s2"),
            nested_file("--b--", "s2", "workflow/worker"),
        ];
        let selection = select(Harness::Pi, files, &scope).unwrap();
        assert_eq!(
            ids(&selection.files),
            ["s1", "s1/worker", "s2", "s2/workflow/worker"]
        );
        assert!(!selection.active_excluded);
    }

    #[test]
    fn all_target_keeps_every_file_in_order() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::All,
            active: vec![],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s2", "s3"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn project_target_keeps_files_of_that_folder_in_order() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::Project(project("/a")),
            active: vec![],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s3"]);
    }

    #[test]
    fn project_without_files_selects_nothing_and_is_not_an_error() {
        let scope = Scope {
            nested: false,
            target: Target::Project(project("/z")),
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert!(selection.files.is_empty());
    }

    #[test]
    fn project_target_selects_no_file_from_a_session_directory() {
        let mut orphan = file("--a--", "s9");
        orphan.project_dir = None;
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::Project(project("/a")),
            active: vec![],
            active_file: None,
        };
        let selection = select(Harness::Pi, vec![orphan, file("--a--", "s1")], &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1"]);
    }

    #[test]
    fn session_target_keeps_files_with_that_id() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::Session("s2".into()),
            active: vec![],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s2"]);
    }

    #[test]
    fn missing_session_id_is_an_error() {
        let scope = Scope {
            nested: false,
            target: Target::Session("nope".into()),
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
        };
        let error = select(Harness::Pi, files(), &scope).unwrap_err();
        assert_eq!(error.to_string(), "session nope not found");
    }

    #[test]
    fn every_matching_active_id_is_removed() {
        let scope = Scope {
            nested: false,
            target: Target::All,
            exclude_projects: vec![],
            active: vec!["s1".into(), "missing".into(), "s3".into()],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s2"]);
        assert!(selection.active_excluded);
    }

    #[test]
    fn active_session_is_removed_under_all() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::All,
            active: vec!["s2".into()],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s3"]);
        assert!(selection.active_excluded);
    }

    #[test]
    fn active_session_is_removed_under_project() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::Project(project("/a")),
            active: vec!["s3".into()],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1"]);
        assert!(selection.active_excluded);
    }

    #[test]
    fn active_session_is_kept_under_session_target() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::Session("s2".into()),
            active: vec!["s2".into()],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s2"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn active_id_matching_no_selected_file_is_not_reported_as_excluded() {
        let scope = Scope {
            exclude_projects: vec![],
            nested: false,
            target: Target::Project(project("/a")),
            active: vec!["s2".into()],
            active_file: None,
        };
        let selection = select(Harness::Pi, files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s3"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn absolute_path_gives_pi_folder_name() {
        let resolved = project("/Users/me/proj-a");
        assert_eq!(resolved.path(), Path::new("/Users/me/proj-a"));
        assert!(resolved.matches("--Users-me-proj-a--"));
    }

    #[test]
    fn relative_path_is_joined_to_cwd() {
        let resolved = project("work/x");
        assert_eq!(resolved.path(), Path::new("/Users/me/work/x"));
        assert!(resolved.matches("--Users-me-work-x--"));
    }

    #[test]
    fn dot_and_dot_dot_are_resolved_by_text() {
        let resolved = project("./a/../b/./c");
        assert_eq!(resolved.path(), Path::new("/Users/me/b/c"));
        assert!(resolved.matches("--Users-me-b-c--"));
        assert_eq!(project(".").path(), Path::new("/Users/me"));
    }

    #[test]
    fn dot_dot_at_root_stays_at_root() {
        let resolved = project("/../../x");
        assert_eq!(resolved.path(), Path::new("/x"));
        let root = project("/..");
        assert_eq!(root.path(), Path::new("/"));
        assert!(root.matches("----"));
    }

    #[test]
    fn trailing_slash_does_not_change_the_result() {
        let resolved = project("/Users/me/proj/");
        assert_eq!(resolved.path(), project("/Users/me/proj").path());
        assert!(resolved.matches("--Users-me-proj--"));
    }

    #[test]
    fn colon_and_backslash_become_dashes() {
        let resolved = project("/c:/a\\b");
        assert!(resolved.matches("--c--a-b--"));
    }
}

mod session_directory {
    use super::{source, touch};
    use rutter::scope::{Location, SessionFile, discover, list};

    #[test]
    fn files_directly_inside_have_no_project_directory() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "2026_two.jsonl");
        touch(dir.path(), "2025_one.jsonl");
        let files = list(&source(Location::SessionDir(dir.path().to_path_buf()))).unwrap();
        assert_eq!(
            files,
            vec![
                SessionFile {
                    path: dir.path().join("2025_one.jsonl"),
                    session_id: "one".into(),
                    parent: None,
                    project_dir: None
                },
                SessionFile {
                    path: dir.path().join("2026_two.jsonl"),
                    session_id: "two".into(),
                    parent: None,
                    project_dir: None
                },
            ]
        );
    }

    #[test]
    fn deeper_files_backups_and_other_extensions_are_left_out() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "keep.jsonl");
        touch(dir.path(), "keep.jsonl.bak-20260723-151303");
        touch(dir.path(), "notes.txt");
        touch(dir.path(), "subagents/worker/deep.jsonl");
        touch(dir.path(), "folder/deep.jsonl");
        let files = discover(&source(Location::SessionDir(dir.path().to_path_buf()))).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].session_id, "keep");
    }

    #[test]
    fn missing_directory_lists_nothing_and_discover_names_it() {
        let parent = tempfile::tempdir().unwrap();
        let source = source(Location::SessionDir(parent.path().join("missing")));
        assert!(list(&source).unwrap().is_empty());
        assert_eq!(
            discover(&source).unwrap_err().to_string(),
            format!("no session files under {}", source.path().display())
        );
    }

    #[test]
    fn empty_directory_fails_naming_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let source = source(Location::SessionDir(dir.path().to_path_buf()));
        assert_eq!(
            discover(&source).unwrap_err().to_string(),
            format!("no session files under {}", dir.path().display())
        );
    }

    #[test]
    fn root_files_keep_their_project_directory() {
        let root = tempfile::tempdir().unwrap();
        touch(root.path(), "a-dir/x.jsonl");
        let files = list(&source(Location::Root(root.path().to_path_buf()))).unwrap();
        assert_eq!(files[0].project_dir.as_deref(), Some("a-dir"));
    }
}
