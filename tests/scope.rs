use rutter::harness::Harness;
use rutter::scope::{Location, SessionFile, Source, discover};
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
        );
        assert_eq!(project.path, Path::new("/Users/me/b/c"));
        assert_eq!(project.dir_name, expected);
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
                project_dir: Some("a-dir".into())
            },
            SessionFile {
                path: root.path().join("a-dir/2026_one.jsonl"),
                session_id: "one".into(),
                project_dir: Some("a-dir".into())
            },
            SessionFile {
                path: root.path().join("b-dir/2026_two.jsonl"),
                session_id: "two".into(),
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
    use rutter::scope::{Project, Scope, SessionFile, Target, select};
    use std::path::{Path, PathBuf};

    fn file(project_dir: &str, id: &str) -> SessionFile {
        SessionFile {
            path: PathBuf::from(format!("/root/{project_dir}/2026_{id}.jsonl")),
            session_id: id.to_owned(),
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
        )
    }

    #[test]
    fn all_target_keeps_every_file_in_order() {
        let scope = Scope {
            target: Target::All,
            active: vec![],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s2", "s3"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn project_target_keeps_files_of_that_folder_in_order() {
        let scope = Scope {
            target: Target::Project(Project {
                path: PathBuf::from("/a"),
                dir_name: "--a--".into(),
            }),
            active: vec![],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s3"]);
    }

    #[test]
    fn project_without_files_selects_nothing_and_is_not_an_error() {
        let scope = Scope {
            target: Target::Project(Project {
                path: PathBuf::from("/z"),
                dir_name: "--z--".into(),
            }),
            active: vec![],
        };
        let selection = select(files(), &scope).unwrap();
        assert!(selection.files.is_empty());
    }

    #[test]
    fn project_target_selects_no_file_from_a_session_directory() {
        let mut orphan = file("--a--", "s9");
        orphan.project_dir = None;
        let scope = Scope {
            target: Target::Project(Project {
                path: PathBuf::from("/a"),
                dir_name: "--a--".into(),
            }),
            active: vec![],
        };
        let selection = select(vec![orphan, file("--a--", "s1")], &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1"]);
    }

    #[test]
    fn session_target_keeps_files_with_that_id() {
        let scope = Scope {
            target: Target::Session("s2".into()),
            active: vec![],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s2"]);
    }

    #[test]
    fn missing_session_id_is_an_error() {
        let scope = Scope {
            target: Target::Session("nope".into()),
            active: vec![],
        };
        let error = select(files(), &scope).unwrap_err();
        assert_eq!(error.to_string(), "session nope not found");
    }

    #[test]
    fn every_matching_active_id_is_removed() {
        let scope = Scope {
            target: Target::All,
            active: vec!["s1".into(), "missing".into(), "s3".into()],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s2"]);
        assert!(selection.active_excluded);
    }

    #[test]
    fn active_session_is_removed_under_all() {
        let scope = Scope {
            target: Target::All,
            active: vec!["s2".into()],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s3"]);
        assert!(selection.active_excluded);
    }

    #[test]
    fn active_session_is_removed_under_project() {
        let scope = Scope {
            target: Target::Project(Project {
                path: PathBuf::from("/a"),
                dir_name: "--a--".into(),
            }),
            active: vec!["s3".into()],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1"]);
        assert!(selection.active_excluded);
    }

    #[test]
    fn active_session_is_kept_under_session_target() {
        let scope = Scope {
            target: Target::Session("s2".into()),
            active: vec!["s2".into()],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s2"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn active_id_matching_no_selected_file_is_not_reported_as_excluded() {
        let scope = Scope {
            target: Target::Project(Project {
                path: PathBuf::from("/a"),
                dir_name: "--a--".into(),
            }),
            active: vec!["s2".into()],
        };
        let selection = select(files(), &scope).unwrap();
        assert_eq!(ids(&selection.files), ["s1", "s3"]);
        assert!(!selection.active_excluded);
    }

    #[test]
    fn absolute_path_gives_pi_folder_name() {
        let resolved = project("/Users/me/proj-a");
        assert_eq!(resolved.path, PathBuf::from("/Users/me/proj-a"));
        assert_eq!(resolved.dir_name, "--Users-me-proj-a--");
    }

    #[test]
    fn relative_path_is_joined_to_cwd() {
        let resolved = project("work/x");
        assert_eq!(resolved.path, PathBuf::from("/Users/me/work/x"));
        assert_eq!(resolved.dir_name, "--Users-me-work-x--");
    }

    #[test]
    fn dot_and_dot_dot_are_resolved_by_text() {
        let resolved = project("./a/../b/./c");
        assert_eq!(resolved.path, PathBuf::from("/Users/me/b/c"));
        assert_eq!(resolved.dir_name, "--Users-me-b-c--");
        assert_eq!(project(".").path, PathBuf::from("/Users/me"));
    }

    #[test]
    fn dot_dot_at_root_stays_at_root() {
        let resolved = project("/../../x");
        assert_eq!(resolved.path, PathBuf::from("/x"));
        assert_eq!(project("/..").path, PathBuf::from("/"));
        assert_eq!(project("/..").dir_name, "----");
    }

    #[test]
    fn trailing_slash_does_not_change_the_result() {
        assert_eq!(project("/Users/me/proj/"), project("/Users/me/proj"));
    }

    #[test]
    fn colon_and_backslash_become_dashes() {
        let resolved = project("/c:/a\\b");
        assert_eq!(resolved.dir_name, "--c--a-b--");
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
                    project_dir: None
                },
                SessionFile {
                    path: dir.path().join("2026_two.jsonl"),
                    session_id: "two".into(),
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
