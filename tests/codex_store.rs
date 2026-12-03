use rutter::harness::Harness;
use rutter::scope::{Location, SessionFile, Source};
use std::fs;
use std::path::Path;

const THREAD: &str = "01a00000-0000-7000-8000-000000000001";

fn first_line(id: &str, root: Option<&str>, cwd: &str) -> String {
    let session_id = root.unwrap_or(id);
    format!(
        r#"{{"timestamp":"2026-12-03T00:14:36.042Z","ordinal":0,"type":"session_meta","payload":{{"session_id":"{session_id}","id":"{id}","timestamp":"2026-12-03T00:14:35.773Z","cwd":"{cwd}","originator":"codex_exec","cli_version":"0.172.0","base_instructions":{{"text":"Base instructions."}},"history_mode":"paginated"}}}}"#
    )
}

fn write(home: &Path, relative: &str, content: &str) -> std::path::PathBuf {
    let path = home.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, format!("{content}\n")).unwrap();
    path
}

fn codex(location: Location) -> Source {
    Source {
        harness: Harness::Codex,
        location,
    }
}

#[test]
fn a_codex_home_lists_rollouts_in_date_folders_with_the_thread_id_and_the_working_directory() {
    let home = tempfile::tempdir().unwrap();
    let path = write(
        home.path(),
        &format!("sessions/2026/12/02/rollout-2026-12-02T18-14-35-{THREAD}.jsonl"),
        &first_line(THREAD, None, "/work/harbor"),
    );
    let files = rutter::scope::list(&codex(Location::Root(home.path().to_path_buf()))).unwrap();
    assert_eq!(
        files,
        [SessionFile {
            path,
            session_id: THREAD.into(),
            project_dir: Some("/work/harbor".into()),
            parent: None,
        }]
    );
}

fn thread(number: u32) -> String {
    format!("01a00000-0000-7000-8000-{number:012}")
}

fn rollout(number: u32) -> String {
    format!("rollout-2026-12-02T18-14-35-{}.jsonl", thread(number))
}

fn ids(files: &[SessionFile]) -> Vec<&str> {
    files.iter().map(|file| file.session_id.as_str()).collect()
}

fn list_home(home: &Path) -> Vec<SessionFile> {
    rutter::scope::list(&codex(Location::Root(home.to_path_buf()))).unwrap()
}

#[test]
fn rollouts_are_found_at_any_depth_below_sessions_and_sorted_by_path() {
    let home = tempfile::tempdir().unwrap();
    for (number, folder) in [
        (1, "sessions"),
        (2, "sessions/2026"),
        (3, "sessions/2026/12/02/deeper"),
    ] {
        let name = rollout(number);
        write(
            home.path(),
            &format!("{folder}/{name}"),
            &first_line(&thread(number), None, "/work/harbor"),
        );
    }
    let files = list_home(home.path());
    assert_eq!(ids(&files), [thread(3), thread(2), thread(1)]);
}

#[test]
fn archived_sessions_are_read_beside_sessions_but_only_directly_inside_the_archive() {
    let home = tempfile::tempdir().unwrap();
    for (number, folder) in [
        (1, "sessions/2026/12/02"),
        (2, "archived_sessions"),
        (3, "archived_sessions/2026/12/02"),
    ] {
        let name = rollout(number);
        write(
            home.path(),
            &format!("{folder}/{name}"),
            &first_line(&thread(number), None, "/work/harbor"),
        );
    }
    let files = list_home(home.path());
    assert_eq!(ids(&files), [thread(2), thread(1)]);
    assert_eq!(
        files[0].path,
        home.path().join("archived_sessions").join(rollout(2))
    );
}

#[test]
fn a_session_directory_lists_only_the_rollouts_directly_inside_it() {
    let directory = tempfile::tempdir().unwrap();
    for (number, folder) in [(1, "."), (2, "2026/12/02"), (3, "sessions")] {
        let name = rollout(number);
        write(
            directory.path(),
            &format!("{folder}/{name}"),
            &first_line(&thread(number), None, "/work/harbor"),
        );
    }
    let files =
        rutter::scope::list(&codex(Location::SessionDir(directory.path().to_path_buf()))).unwrap();
    assert_eq!(ids(&files), [thread(1)]);
}

#[test]
fn files_with_other_names_are_skipped() {
    let home = tempfile::tempdir().unwrap();
    let folder = "sessions/2026/12/02";
    let line = first_line(&thread(1), None, "/work/harbor");
    for name in [
        format!("{}.tmp", rollout(1)),
        format!("{}.paginated.tmp", rollout(1)),
        format!(".{}", rollout(1)),
        "rollout-compress-1a2b3c.tmp".to_owned(),
        ".rollout-materialize-1a2b3c".to_owned(),
        format!("{}.jsonl", thread(1)),
        rollout(1).replace(".jsonl", ".json"),
        rollout(1).replace("rollout-", "session-"),
    ] {
        write(home.path(), &format!("{folder}/{name}"), &line);
    }
    assert_eq!(list_home(home.path()), []);
}

#[test]
fn a_rewind_file_keeps_its_rollout_id_in_the_session_id() {
    let home = tempfile::tempdir().unwrap();
    let id = format!("{}_{}", thread(1), thread(2));
    write(
        home.path(),
        &format!("sessions/2026/12/02/rollout-2026-12-02T18-25-39-{id}.jsonl"),
        &first_line(&thread(1), None, "/work/harbor"),
    );
    assert_eq!(ids(&list_home(home.path())), [id]);
}

#[test]
fn a_rollout_name_without_the_time_keeps_the_rest_as_its_session_id() {
    let home = tempfile::tempdir().unwrap();
    for name in [
        "rollout-harbor.jsonl",
        "rollout-2026-12-02-harbor-é.jsonl",
        "rollout-2026-12-02T18-14-3x-garden.jsonl",
    ] {
        write(
            home.path(),
            &format!("sessions/{name}"),
            &first_line(&thread(1), None, "/work/harbor"),
        );
    }
    assert_eq!(
        ids(&list_home(home.path())),
        [
            "2026-12-02-harbor-é",
            "2026-12-02T18-14-3x-garden",
            "harbor"
        ]
    );
}

#[test]
fn files_whose_first_line_is_not_session_meta_are_skipped() {
    let home = tempfile::tempdir().unwrap();
    let meta = first_line(&thread(9), None, "/work/harbor");
    for (number, content) in [
        (1, r#"{"timestamp":"2026-12-03T00:14:36.042Z","ordinal":1,"type":"event_msg","payload":{"type":"task_started","cwd":"/work/harbor"}}"#.to_owned()),
        (2, r#"{"id":"01a00000-0000-7000-8000-000000000002","timestamp":"2025-07-01T09:00:00.000Z","instructions":"Old instructions.","cwd":"/work/harbor"}"#.to_owned()),
        (3, r#"{"type":"session_meta","payload":"/work/harbor"}"#.to_owned()),
        (4, "not json".to_owned()),
        (5, String::new()),
        (6, format!("\n{meta}")),
        (7, format!("[{meta}]")),
    ] {
        write(home.path(), &format!("sessions/{}", rollout(number)), &content);
    }
    let path = home.path().join("sessions").join(rollout(8));
    fs::write(&path, b"\xff\n").unwrap();
    write(home.path(), &format!("sessions/{}", rollout(9)), &meta);
    assert_eq!(ids(&list_home(home.path())), [thread(9)]);
}

#[test]
fn a_missing_or_empty_codex_home_fails_naming_the_home() {
    let parent = tempfile::tempdir().unwrap();
    let empty = parent.path().join("empty");
    fs::create_dir_all(empty.join("sessions/2026/12/02")).unwrap();
    for home in [parent.path().join("missing"), empty] {
        let source = codex(Location::Root(home.clone()));
        assert_eq!(rutter::scope::list(&source).unwrap(), []);
        assert_eq!(
            rutter::scope::discover(&source).unwrap_err().to_string(),
            format!("no session files under {}", home.display())
        );
    }
}

#[cfg(unix)]
#[test]
fn unreadable_rollouts_and_folders_report_the_path_and_reason() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let file = write(
        home.path(),
        &format!("sessions/2026/12/02/{}", rollout(1)),
        &first_line(&thread(1), None, "/work/harbor"),
    );
    for path in [file, home.path().join("sessions/2026/12")] {
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let reason = if path.is_dir() {
            fs::read_dir(&path).err()
        } else {
            fs::File::open(&path).err()
        };
        let result = rutter::scope::list(&codex(Location::Root(home.path().to_path_buf())));
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        let Some(reason) = reason else {
            eprintln!("skipped: this user can read files without read permission, as root can");
            return;
        };
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("cannot read {}: {reason}", path.display())
        );
    }
}

#[test]
fn files_and_folders_removed_during_the_listing_are_skipped() {
    for _ in 0..4 {
        let home = tempfile::tempdir().unwrap();
        let sessions = home.path().join("sessions");
        for number in 0..2000 {
            let folder = format!("sessions/2026/12/{:02}", number % 28 + 1);
            write(
                home.path(),
                &format!("{folder}/{}", rollout(number)),
                &first_line(&thread(number), None, "/work/harbor"),
            );
        }
        std::thread::scope(|threads| {
            threads.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(1));
                fs::remove_dir_all(&sessions).unwrap();
            });
            list_home(home.path());
        });
    }
}

#[test]
fn a_file_whose_session_id_names_another_thread_is_a_nested_session_of_that_root() {
    let home = tempfile::tempdir().unwrap();
    let root = write(
        home.path(),
        &format!("sessions/2026/12/02/{}", rollout(1)),
        &first_line(&thread(1), None, "/work/harbor"),
    );
    let child = write(
        home.path(),
        &format!("sessions/2026/12/02/{}", rollout(2)),
        &first_line(&thread(2), Some(&thread(1)), "/work/harbor"),
    );
    let source = codex(Location::Root(home.path().to_path_buf()));
    let top_level = SessionFile {
        path: root,
        session_id: thread(1),
        project_dir: Some("/work/harbor".into()),
        parent: None,
    };
    assert_eq!(
        rutter::scope::list(&source).unwrap(),
        std::slice::from_ref(&top_level)
    );
    assert_eq!(
        rutter::scope::list_nested(&source).unwrap(),
        [
            top_level,
            SessionFile {
                path: child,
                session_id: format!("{}/{}", thread(1), thread(2)),
                project_dir: Some("/work/harbor".into()),
                parent: Some(thread(1)),
            },
        ]
    );
}

fn meta_with(payload: &str) -> String {
    format!(
        r#"{{"timestamp":"2026-12-03T00:14:36.042Z","type":"session_meta","payload":{{{payload},"timestamp":"2026-12-03T00:14:35.773Z","cwd":"/work/harbor","base_instructions":{{"text":"Base instructions."}}}}}}"#
    )
}

#[test]
fn the_root_comes_from_session_id_or_in_older_files_from_parent_thread_id() {
    let home = tempfile::tempdir().unwrap();
    let (root, child, older, grandchild, fork, legacy) = (
        thread(1),
        thread(2),
        thread(3),
        thread(4),
        thread(5),
        thread(6),
    );
    for (number, payload) in [
        (1, format!(r#""session_id":"{root}","id":"{root}""#)),
        (
            2,
            format!(r#""session_id":"{root}","id":"{child}","parent_thread_id":"{root}""#),
        ),
        (3, format!(r#""id":"{older}","parent_thread_id":"{root}""#)),
        (
            4,
            format!(r#""session_id":"{root}","id":"{grandchild}","parent_thread_id":"{child}""#),
        ),
        (
            5,
            format!(r#""session_id":"{fork}","id":"{fork}","forked_from_id":"{root}""#),
        ),
        (6, format!(r#""id":"{legacy}""#)),
    ] {
        write(
            home.path(),
            &format!("sessions/2026/12/02/{}", rollout(number)),
            &meta_with(&payload),
        );
    }
    let files =
        rutter::scope::list_nested(&codex(Location::Root(home.path().to_path_buf()))).unwrap();
    let pairs: Vec<_> = files
        .iter()
        .map(|file| (file.session_id.clone(), file.parent.clone()))
        .collect();
    assert_eq!(
        pairs,
        [
            (root.clone(), None),
            (format!("{root}/{child}"), Some(root.clone())),
            (format!("{root}/{older}"), Some(root.clone())),
            (format!("{root}/{grandchild}"), Some(root.clone())),
            (fork, None),
            (legacy, None),
        ]
    );
}

#[test]
fn a_nested_session_takes_the_project_of_its_root_or_its_own_when_the_root_is_missing() {
    let home = tempfile::tempdir().unwrap();
    for (number, root, cwd) in [
        (1, None, "/work/harbor"),
        (2, Some(thread(1)), "/work/garden"),
        (3, Some(thread(9)), "/work/garden"),
    ] {
        write(
            home.path(),
            &format!("sessions/2026/12/02/{}", rollout(number)),
            &first_line(&thread(number), root.as_deref(), cwd),
        );
    }
    let files =
        rutter::scope::list_nested(&codex(Location::Root(home.path().to_path_buf()))).unwrap();
    let projects: Vec<_> = files
        .iter()
        .map(|file| {
            (
                file.session_id.clone(),
                file.project_dir.as_deref().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        projects,
        [
            (thread(1), "/work/harbor"),
            (format!("{}/{}", thread(1), thread(2)), "/work/harbor"),
            (format!("{}/{}", thread(9), thread(3)), "/work/garden"),
        ]
    );
}

fn write_compressed(home: &Path, relative: &str, content: &str) -> std::path::PathBuf {
    let path = home.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text = format!("{content}\n");
    let compressed = ruzstd::encoding::compress_to_vec(
        text.as_bytes(),
        ruzstd::encoding::CompressionLevel::Fastest,
    );
    fs::write(&path, compressed).unwrap();
    path
}

#[test]
fn a_compressed_rollout_is_listed_with_the_id_and_project_of_its_first_line() {
    let home = tempfile::tempdir().unwrap();
    let path = write_compressed(
        home.path(),
        &format!("sessions/2026/12/02/{}.zst", rollout(1)),
        &first_line(&thread(1), None, "/work/garden"),
    );
    assert_eq!(
        list_home(home.path()),
        [SessionFile {
            path,
            session_id: thread(1),
            project_dir: Some("/work/garden".into()),
            parent: None,
        }]
    );
}

#[test]
fn the_plain_copy_of_a_rollout_wins_over_its_compressed_copy() {
    let home = tempfile::tempdir().unwrap();
    let folder = "sessions/2026/12/02";
    let plain = write(
        home.path(),
        &format!("{folder}/{}", rollout(1)),
        &first_line(&thread(1), None, "/work/harbor"),
    );
    write_compressed(
        home.path(),
        &format!("{folder}/{}.zst", rollout(1)),
        &first_line(&thread(1), None, "/work/harbor"),
    );
    let compressed_only = write_compressed(
        home.path(),
        &format!("{folder}/{}.zst", rollout(2)),
        &first_line(&thread(2), None, "/work/harbor"),
    );
    let paths: Vec<_> = list_home(home.path())
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(paths, [plain, compressed_only]);
}

#[test]
fn the_copy_in_sessions_wins_over_the_copy_in_archived_sessions() {
    let home = tempfile::tempdir().unwrap();
    let line = |number| first_line(&thread(number), None, "/work/harbor");
    let active = write(
        home.path(),
        &format!("sessions/2026/12/02/{}", rollout(1)),
        &line(1),
    );
    write(
        home.path(),
        &format!("archived_sessions/{}", rollout(1)),
        &line(1),
    );
    let compressed = write_compressed(
        home.path(),
        &format!("sessions/2026/12/02/{}.zst", rollout(2)),
        &line(2),
    );
    write(
        home.path(),
        &format!("archived_sessions/{}", rollout(2)),
        &line(2),
    );
    let archived = write(
        home.path(),
        &format!("archived_sessions/{}", rollout(3)),
        &line(3),
    );
    let paths: Vec<_> = list_home(home.path())
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(paths, [archived, active, compressed]);
}

#[test]
fn a_codex_project_matches_the_working_directory_exactly_or_as_a_glob() {
    use rutter::scope::Project;
    let resolve = |path: &str| {
        Project::resolve(
            Harness::Codex,
            Path::new(path),
            Path::new("/work"),
            Some(Path::new("/home/me")),
        )
        .unwrap()
    };
    let exact = resolve("./harbor/../harbor/");
    assert_eq!(exact.path(), Path::new("/work/harbor"));
    assert!(exact.matches("/work/harbor"));
    for other in [
        "/work/harbor/sub",
        "/work",
        "-work-harbor",
        "/work/Harbor",
        "/work/harbor/",
    ] {
        assert!(!exact.matches(other), "{other}");
    }
    assert!(resolve("~/proj").matches("/home/me/proj"));
    let pattern = resolve("/work/*");
    for path in ["/work/harbor", "/work/garden/sub", "/work/"] {
        assert!(pattern.matches(path), "{path}");
    }
    assert!(!pattern.matches("/private/work/harbor"));
    let one = resolve("/work/g?rden");
    assert!(one.matches("/work/garden"));
    assert!(!one.matches("/work/gaarden"));
}

fn caller_scope(active: &str, nested: bool) -> rutter::scope::Scope {
    rutter::scope::Scope {
        target: rutter::scope::Target::All,
        exclude_projects: vec![],
        active: vec![active.into()],
        active_file: None,
        nested,
    }
}

fn codex_file(id: &str, parent: Option<&str>) -> SessionFile {
    SessionFile {
        path: format!("/codex/{id}.jsonl").into(),
        session_id: id.into(),
        project_dir: Some("/work/harbor".into()),
        parent: parent.map(Into::into),
    }
}

#[test]
fn a_top_level_codex_caller_leaves_out_every_file_of_its_thread_and_its_sub_agents() {
    let files = || {
        vec![
            codex_file("T", None),
            codex_file("T_R1", None),
            codex_file("T_R2", None),
            codex_file("T/C", Some("T")),
            codex_file("T/C_R", Some("T")),
            codex_file("TX", None),
            codex_file("U", None),
            codex_file("U/T", Some("U")),
        ]
    };
    for nested in [false, true] {
        let selection =
            rutter::scope::select(Harness::Codex, files(), &caller_scope("T", nested)).unwrap();
        let expected = if nested {
            vec!["TX", "U", "U/T"]
        } else {
            vec!["TX", "U"]
        };
        assert_eq!(ids(&selection.files), expected);
        assert!(selection.active_excluded);
    }
}

#[test]
fn a_sub_agent_caller_leaves_out_its_own_files_and_its_root_but_not_the_other_sub_agents() {
    let files = || {
        vec![
            codex_file("S", None),
            codex_file("S_R", None),
            codex_file("S/C", Some("S")),
            codex_file("S/C_R", Some("S")),
            codex_file("S/CX", Some("S")),
            codex_file("S/D", Some("S")),
            codex_file("C", None),
            codex_file("U", None),
        ]
    };
    for nested in [false, true] {
        let selection =
            rutter::scope::select(Harness::Codex, files(), &caller_scope("S/C", nested)).unwrap();
        let expected = if nested {
            vec!["S/CX", "S/D", "C", "U"]
        } else {
            vec!["C", "U"]
        };
        assert_eq!(ids(&selection.files), expected);
        assert!(selection.active_excluded);
    }
}

#[test]
fn a_compressed_rollout_that_cannot_be_decoded_reports_its_path() {
    let home = tempfile::tempdir().unwrap();
    let path = write(
        home.path(),
        &format!("sessions/2026/12/02/{}.zst", rollout(1)),
        "not zstd",
    );
    let error = rutter::scope::list(&codex(Location::Root(home.path().to_path_buf())))
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with(&format!("cannot read {}: ", path.display())),
        "{error}"
    );
}

#[test]
fn the_session_table_of_the_fixture_readme_matches_the_listing() {
    let home = Path::new("fixtures/codex");
    let readme = fs::read_to_string(home.join("README.md")).unwrap();
    let section = readme
        .split("## Session files")
        .nth(1)
        .unwrap()
        .split("\n## ")
        .next()
        .unwrap();
    let rows: Vec<Vec<String>> = section
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            line.trim_matches('|')
                .split(" | ")
                .map(|cell| cell.trim().trim_matches('`').to_owned())
                .collect()
        })
        .collect();
    let mut expected = Vec::new();
    let mut tabled = Vec::new();
    for row in &rows {
        tabled.push(home.join(&row[0]));
        if row[1] != "Not read" {
            expected.push(SessionFile {
                path: home.join(&row[0]),
                session_id: row[1].clone(),
                project_dir: Some(row[2].clone()),
                parent: (!row[3].is_empty()).then(|| row[3].clone()),
            });
        }
    }
    expected.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        rutter::scope::list_nested(&codex(Location::Root(home.to_path_buf()))).unwrap(),
        expected
    );
    let mut present = Vec::new();
    for directory in [home.join("sessions"), home.join("archived_sessions")] {
        let mut folders = vec![directory];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    present.push(path);
                }
            }
        }
    }
    present.sort();
    tabled.sort();
    assert_eq!(tabled, present);
}
