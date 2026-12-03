use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::{json_document, scrubbed_command};

struct Fixture {
    harness: &'static str,
    root: &'static str,
    active_variable: &'static str,
    parent: &'static str,
    nested: &'static str,
    other: &'static str,
    nested_entries: &'static [&'static str],
    /// The timestamp, kind and text of the one block of each nested entry.
    nested_blocks: &'static [(&'static str, &'static str, &'static str)],
    project_a: &'static str,
    project_b: &'static str,
}

const PI: Fixture = Fixture {
    harness: "pi",
    root: "fixtures/sessions",
    active_variable: "PI_SESSION_ID",
    parent: "aaaaaaaa-0000-4000-8000-000000000001",
    nested: "aaaaaaaa-0000-4000-8000-000000000001/subagents/worker-1a2b3c4d5e6f",
    other: "bbbbbbbb-0000-4000-8000-000000000002",
    nested_entries: &["c1"],
    nested_blocks: &[("2026-01-03T09:00:01.000Z", "user", "markersubagent")],
    project_a: "/Users/me/proj-a",
    project_b: "/Users/me/proj-b",
};

const CLAUDE_CODE: Fixture = Fixture {
    harness: "claude-code",
    root: "fixtures/claude-code/projects",
    active_variable: "CLAUDE_CODE_SESSION_ID",
    parent: "11111111-0000-4000-8000-000000000001",
    nested: "11111111-0000-4000-8000-000000000001/subagents/agent-a1b2c3",
    other: "22222222-0000-4000-8000-000000000002",
    nested_entries: &["s01", "s02"],
    nested_blocks: &[
        ("2026-01-01T09:00:30.000Z", "user", "markersubagent harbor"),
        (
            "2026-01-01T09:00:31.000Z",
            "assistant",
            "markersubagent garden",
        ),
    ],
    project_a: "/Users/me/proj-a",
    project_b: "/Users/me/proj-b",
};

const FIXTURES: [&Fixture; 2] = [&PI, &CLAUDE_CODE];

const ALL_KINDS: [&str; 6] = [
    "user",
    "assistant",
    "thinking",
    "tool_call",
    "tool_result",
    "custom_message",
];

impl Fixture {
    fn command(&self) -> Command {
        let mut command = scrubbed_command();
        command.args(["--harness", self.harness, "--root", self.root]);
        command
    }

    fn json(&self, args: &[&str]) -> Value {
        self.json_in(&[], args)
    }

    fn json_in(&self, env: &[(&str, &str)], args: &[&str]) -> Value {
        let mut command = self.command();
        for (name, value) in env {
            command.env(name, value);
        }
        json_document(command.args(args))
    }

    /// The `scope` object over `sessions` selected files, with `fields` in
    /// place of the defaults.
    fn scope(&self, sessions: usize, fields: Value) -> Value {
        let mut scope = json!({
            "sessions": sessions,
            "harness": self.harness,
            "project": null,
            "exclude_projects": [],
            "session": null,
            "since": null,
            "until": null,
            "nested": false,
            "active_excluded": false
        });
        for (key, value) in fields.as_object().unwrap() {
            scope[key] = value.clone();
        }
        scope
    }

    fn nested_window(&self) -> Value {
        self.nested_entries
            .iter()
            .zip(self.nested_blocks)
            .map(|(id, (timestamp, kind, text))| {
                json!({
                    "id": id,
                    "timestamp": timestamp,
                    "boundary": null,
                    "blocks": [{"kind": kind, "text": text}]
                })
            })
            .collect()
    }
}

fn toon_document(command: &mut Command) -> Value {
    let output = command.arg("--format=toon").assert().success().stderr("");
    let text = std::str::from_utf8(&output.get_output().stdout).unwrap();
    toon_format::decode_default(text).unwrap()
}

/// The session ids of the rows of a `sessions` document, sorted.
fn listed_ids(document: &Value) -> Vec<&str> {
    let mut ids: Vec<_> = document["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["session_id"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    ids
}

fn sorted(mut ids: Vec<&str>) -> Vec<&str> {
    ids.sort_unstable();
    ids
}

fn assert_selected_sessions(report: &Value, expected: &[&str]) {
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(listed_ids(report), expected, "{report}");
    assert_eq!(report["scope"]["sessions"], expected.len(), "{report}");
}

#[test]
fn project_selects_whole_case_sensitive_folder_names_for_both_harnesses() {
    for fixture in FIXTURES {
        let (a, b, child) = (fixture.parent, fixture.other, fixture.nested);
        for (value, with_nested, expected) in [
            (fixture.project_a, false, vec![a]),
            ("~/other/../proj-*", false, vec![a, b]),
            ("/U*/proj-?", true, vec![a, b, child]),
            ("/Users/me/proj-a*", true, vec![a, child]),
            ("/Users/me/proj-??", true, vec![]),
            ("/users/me/proj-?", true, vec![]),
            ("/me/proj-?", true, vec![]),
        ] {
            let mut args = vec!["sessions", "--project", value];
            if with_nested {
                args.push("--nested");
            }
            let report = fixture.json_in(&[("HOME", "/Users/me")], &args);
            assert_selected_sessions(&report, &expected);
            assert_eq!(
                report["scope"]["project"],
                if value.starts_with('~') {
                    "/Users/me/proj-*"
                } else {
                    value
                }
            );
        }
    }
}

#[test]
fn excluded_projects_win_and_remove_their_nested_sessions() {
    for fixture in FIXTURES {
        for (excluded, expected) in [
            (vec![fixture.project_a], vec![fixture.other]),
            (vec!["~/proj-?"], vec![]),
            (
                vec![fixture.project_b],
                vec![fixture.parent, fixture.nested],
            ),
            (vec![fixture.project_b, "~/proj-?"], vec![]),
            (vec!["~/proj-a", "/Users/me/proj-*b"], vec![]),
        ] {
            let mut args = vec!["sessions", "--nested", "--project", "/Users/me/proj-*"];
            for &project in &excluded {
                args.extend(["--exclude-project", project]);
            }
            let report = fixture.json_in(&[("HOME", "/Users/me")], &args);
            assert_selected_sessions(&report, &expected);
        }
    }
}

#[test]
fn project_exclusions_do_not_count_as_active_session_exclusions() {
    for fixture in FIXTURES {
        for (excluded, include_active, count, active_excluded) in [
            (fixture.project_a, false, 1, false),
            (fixture.project_a, true, 1, false),
            (fixture.project_b, false, 0, true),
            (fixture.project_b, true, 2, false),
        ] {
            let mut args = vec!["sessions", "--nested", "--exclude-project", excluded];
            if include_active {
                args.push("--include-active");
            }
            let env = [(fixture.active_variable, fixture.parent)];
            let report = fixture.json_in(&env, &args);
            assert_eq!(report["total"], count, "{report}");
            assert_eq!(
                report["scope"]["active_excluded"], active_excluded,
                "{report}"
            );
        }
    }
}

#[test]
fn search_sessions_and_tools_report_project_filters_in_json_and_toon() {
    for fixture in FIXTURES {
        for subcommand in [
            &["search", "--keyword", "harbor"][..],
            &["sessions"],
            &["tools"],
        ] {
            let command = || {
                let mut command = fixture.command();
                command.env("HOME", "/Users/me").args(subcommand).args([
                    "--project",
                    "~/proj-*",
                    "--exclude-project",
                    "/private/*",
                    "--exclude-project",
                    "~/proj-?",
                ]);
                command
            };
            let json = json_document(&mut command());
            let toon = toon_document(&mut command());
            assert_eq!(json, toon);
            assert_eq!(json["scope"]["project"], "/Users/me/proj-*");
            assert_eq!(
                json["scope"]["exclude_projects"],
                json!(["/private/*", "/Users/me/proj-?"])
            );
            assert_eq!(json["scope"]["sessions"], 0);
            assert_eq!(json["total"], 0);
        }
    }
}

#[test]
fn active_nested_pi_caller_leaves_out_itself_and_its_parent_but_not_its_sibling() {
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("stamp_parent.jsonl");
    let workers = directory.path().join("stamp_parent/workers");
    std::fs::create_dir_all(&workers).unwrap();
    let fixture = "fixtures/sessions/--Users-me-proj-a--/2026-01-01T09-00-00-000Z_aaaaaaaa-0000-4000-8000-000000000001.jsonl";
    for path in [
        &parent,
        &workers.join("caller.jsonl"),
        &workers.join("sibling.jsonl"),
    ] {
        std::fs::copy(fixture, path).unwrap();
    }
    for command in [vec!["sessions"], vec!["search", "--keyword", "harbor"]] {
        for (options, expected, excluded) in [
            (vec![], vec![], true),
            (vec!["--nested"], vec!["parent/workers/sibling"], true),
            (
                vec!["--nested", "--include-active"],
                vec!["parent", "parent/workers/caller", "parent/workers/sibling"],
                false,
            ),
            (
                vec!["--session", "parent/workers/caller"],
                vec!["parent/workers/caller"],
                false,
            ),
            (
                vec!["--session", "parent", "--nested"],
                vec!["parent", "parent/workers/caller", "parent/workers/sibling"],
                false,
            ),
        ] {
            let document = json_document(
                scrubbed_command()
                    .env("PI_SESSION_ID", "does-not-match-the-file-id")
                    .env("PI_SESSION_FILE", workers.join("./caller.jsonl"))
                    .args(["--harness", "pi", "--session-dir"])
                    .arg(directory.path())
                    .args(&command)
                    .args(&options),
            );
            let rows = document[if command[0] == "sessions" {
                "sessions"
            } else {
                "hits"
            }]
            .as_array()
            .unwrap();
            let ids: std::collections::BTreeSet<_> = rows
                .iter()
                .map(|row| row["session_id"].as_str().unwrap())
                .collect();
            assert_eq!(ids, expected.into_iter().collect(), "{document}");
            assert_eq!(document["scope"]["active_excluded"], excluded, "{document}");
        }
    }
}

#[cfg(unix)]
#[test]
fn commands_read_nested_directories_only_when_the_selection_needs_them() {
    use std::os::unix::fs::PermissionsExt;
    for fixture in FIXTURES {
        let directory = tempfile::tempdir().unwrap();
        let files = rutter::scope::list(&rutter::scope::Source {
            harness: if fixture.harness == "pi" {
                rutter::harness::Harness::Pi
            } else {
                rutter::harness::Harness::ClaudeCode
            },
            location: rutter::scope::Location::Root(fixture.root.into()),
        })
        .unwrap();
        let original = files
            .iter()
            .find(|file| file.session_id == fixture.parent)
            .unwrap();
        let parent = directory.path().join(original.path.file_name().unwrap());
        std::fs::copy(&original.path, &parent).unwrap();
        let nested = parent.with_extension("");
        std::fs::create_dir(&nested).unwrap();
        std::fs::copy(&original.path, nested.join("worker.jsonl")).unwrap();
        std::fs::set_permissions(&nested, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read_dir(&nested).is_ok() {
            eprintln!("skipped: this user can read files without read permission, as root can");
            return;
        }
        let command = || {
            let mut command = scrubbed_command();
            command
                .args(["--harness", fixture.harness, "--session-dir"])
                .arg(directory.path());
            command
        };
        let anchor = if fixture.harness == "pi" { "a1" } else { "a01" };
        for args in [
            vec!["sessions"],
            vec!["search", "--keyword", "harbor"],
            vec!["show", fixture.parent, "--around", anchor],
        ] {
            command().args(args).assert().success().stderr("");
        }
        let nested_id = format!("{}/worker", fixture.parent);
        let needs_nested = [
            vec!["sessions", "--nested"],
            vec!["search", "--keyword", "harbor", "--nested"],
            vec!["sessions", "--session", &nested_id],
            vec!["show", &nested_id, "--around", anchor],
        ];
        for args in &needs_nested {
            let output = command().args(args).assert().code(1).stdout("");
            assert!(!output.get_output().stderr.is_empty(), "{args:?}");
        }
        std::fs::set_permissions(&nested, std::fs::Permissions::from_mode(0o700)).unwrap();
        let [sessions, search, session, show] =
            needs_nested.map(|args| json_document(command().args(args)));
        assert!(
            listed_ids(&sessions).contains(&nested_id.as_str()),
            "{sessions}"
        );
        assert!(
            search["hits"]
                .as_array()
                .unwrap()
                .iter()
                .any(|hit| hit["session_id"] == nested_id.as_str()),
            "{search}"
        );
        assert_eq!(listed_ids(&session), [nested_id.as_str()]);
        assert_eq!(show["session_id"], nested_id.as_str());
        assert_eq!(show["anchor_id"], anchor);
    }
}

#[test]
fn search_without_nested_finds_nothing_in_the_nested_transcript() {
    for fixture in FIXTURES {
        let document = fixture.json(&["search", "--keyword", "markersubagent", "--kinds", "all"]);
        assert_eq!(document["hits"], json!([]), "{}", fixture.harness);
        assert_eq!(document["total"], 0, "{}", fixture.harness);
        assert_eq!(document["searched"], json!(ALL_KINDS));
        assert_eq!(document["not_searched"], json!([]));
        assert_eq!(document["scope"], fixture.scope(2, json!({})));
    }
}

fn hit_pairs(document: &Value) -> Vec<(String, String)> {
    let mut pairs: Vec<_> = document["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| {
            (
                hit["session_id"].as_str().unwrap().to_string(),
                hit["entry_id"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    pairs.sort();
    pairs
}

fn expected_nested_hits(fixture: &Fixture) -> Vec<(String, String)> {
    fixture
        .nested_entries
        .iter()
        .map(|entry| (fixture.nested.to_string(), entry.to_string()))
        .collect()
}

#[test]
fn the_pi_transcript_directly_under_a_project_folder_stays_unfound_with_nested() {
    let document = PI.json(&[
        "search",
        "--keyword",
        "markeroldsubagent",
        "--kinds",
        "all",
        "--nested",
    ]);
    assert_eq!(document["hits"], json!([]));
    assert_eq!(document["total"], 0);
    assert_eq!(document["searched"], json!(ALL_KINDS));
    assert_eq!(document["not_searched"], json!([]));
    assert_eq!(document["scope"], PI.scope(3, json!({"nested": true})));
}

#[test]
fn sessions_with_nested_lists_the_nested_session_beside_its_parent() {
    for fixture in FIXTURES {
        let document = fixture.json(&["sessions", "--nested"]);
        assert_eq!(
            listed_ids(&document),
            sorted(vec![fixture.parent, fixture.nested, fixture.other]),
            "{document}"
        );
        assert_eq!(document["total"], 3);
        assert_eq!(document["scope"], fixture.scope(3, json!({"nested": true})));
    }
}

#[test]
fn sessions_without_nested_lists_only_the_top_level_sessions() {
    for fixture in FIXTURES {
        let document = fixture.json(&["sessions"]);
        assert_eq!(
            listed_ids(&document),
            sorted(vec![fixture.parent, fixture.other]),
            "{document}"
        );
        assert_eq!(document["scope"], fixture.scope(2, json!({})));
    }
}

#[test]
fn json_show_opens_the_nested_session_around_the_hit_entry() {
    for fixture in FIXTURES {
        for anchor in fixture.nested_entries {
            let document = fixture.json(&["show", fixture.nested, "--around", anchor]);
            assert_eq!(document["session_id"], fixture.nested);
            assert_eq!(document["anchor_id"], *anchor);
            assert_eq!(document["entries"], fixture.nested_window());
        }
    }
}

#[test]
fn json_search_with_nested_carries_the_nested_id_in_hits_and_the_nested_key_in_scope() {
    for fixture in FIXTURES {
        let document = fixture.json(&[
            "search",
            "--keyword",
            "markersubagent",
            "--kinds",
            "all",
            "--nested",
        ]);
        assert_eq!(hit_pairs(&document), expected_nested_hits(fixture));
        assert_eq!(document["scope"], fixture.scope(3, json!({"nested": true})));
    }
}

#[test]
fn session_option_accepts_a_nested_id_without_nested() {
    for fixture in FIXTURES {
        let document = fixture.json(&["sessions", "--session", fixture.nested]);
        assert_eq!(listed_ids(&document), [fixture.nested], "{document}");
        assert_eq!(document["total"], 1);
        assert_eq!(
            document["scope"],
            fixture.scope(1, json!({"session": fixture.nested}))
        );
    }
}

#[test]
fn session_option_accepts_a_nested_id_with_nested_and_adds_nothing() {
    for fixture in FIXTURES {
        let document = fixture.json(&["sessions", "--session", fixture.nested, "--nested"]);
        assert_eq!(listed_ids(&document), [fixture.nested], "{document}");
        assert_eq!(
            document["scope"],
            fixture.scope(1, json!({"session": fixture.nested, "nested": true}))
        );
    }
}

#[test]
fn search_with_a_nested_session_id_finds_its_hits_without_nested() {
    for fixture in FIXTURES {
        let document = fixture.json(&[
            "search",
            "--keyword",
            "markersubagent",
            "--kinds",
            "all",
            "--session",
            fixture.nested,
        ]);
        assert_eq!(hit_pairs(&document), expected_nested_hits(fixture));
        assert_eq!(document["scope"]["nested"], false);
    }
}

#[test]
fn session_option_with_a_parent_id_adds_the_nested_sessions_only_with_nested() {
    for fixture in FIXTURES {
        let without = fixture.json(&["sessions", "--session", fixture.parent]);
        assert_eq!(listed_ids(&without), [fixture.parent], "{without}");
        assert_eq!(
            without["scope"],
            fixture.scope(1, json!({"session": fixture.parent}))
        );

        let with = fixture.json(&["sessions", "--session", fixture.parent, "--nested"]);
        assert_eq!(
            listed_ids(&with),
            sorted(vec![fixture.parent, fixture.nested]),
            "{with}"
        );
        assert_eq!(
            with["scope"],
            fixture.scope(2, json!({"session": fixture.parent, "nested": true}))
        );
    }
}

#[test]
fn search_with_a_parent_id_and_nested_finds_the_nested_hits() {
    for fixture in FIXTURES {
        let document = fixture.json(&[
            "search",
            "--keyword",
            "markersubagent",
            "--kinds",
            "all",
            "--session",
            fixture.parent,
            "--nested",
        ]);
        assert_eq!(hit_pairs(&document), expected_nested_hits(fixture));
        assert_eq!(document["scope"]["sessions"], 2);
    }
}

#[test]
fn project_with_nested_brings_the_nested_sessions_of_that_project() {
    for fixture in FIXTURES {
        let document = fixture.json(&["sessions", "--project", fixture.project_a, "--nested"]);
        assert_eq!(
            listed_ids(&document),
            sorted(vec![fixture.parent, fixture.nested]),
            "{document}"
        );
        assert_eq!(
            document["scope"],
            fixture.scope(2, json!({"project": fixture.project_a, "nested": true}))
        );
    }
}

#[test]
fn project_with_nested_leaves_out_the_nested_sessions_of_other_projects() {
    for fixture in FIXTURES {
        let document = fixture.json(&["sessions", "--project", fixture.project_b, "--nested"]);
        assert_eq!(listed_ids(&document), [fixture.other], "{document}");
        assert_eq!(
            document["scope"],
            fixture.scope(1, json!({"project": fixture.project_b, "nested": true}))
        );

        let search = fixture.json(&[
            "search",
            "--keyword",
            "markersubagent",
            "--kinds",
            "all",
            "--project",
            fixture.project_b,
            "--nested",
        ]);
        assert_eq!(search["total"], 0, "{search}");
    }
}

#[test]
fn the_active_parent_takes_its_nested_sessions_out_with_it() {
    for fixture in FIXTURES {
        let env = [(fixture.active_variable, fixture.parent)];
        let document = fixture.json_in(&env, &["sessions", "--nested"]);
        assert_eq!(listed_ids(&document), [fixture.other], "{document}");
        assert_eq!(
            document["scope"],
            fixture.scope(1, json!({"nested": true, "active_excluded": true}))
        );

        let search = fixture.json_in(
            &env,
            &[
                "search",
                "--keyword",
                "markersubagent",
                "--kinds",
                "all",
                "--nested",
            ],
        );
        assert_eq!(search["total"], 0, "{search}");
    }
}

#[test]
fn include_active_brings_the_active_parent_and_its_nested_sessions_back() {
    for fixture in FIXTURES {
        let env = [(fixture.active_variable, fixture.parent)];
        let document = fixture.json_in(&env, &["sessions", "--nested", "--include-active"]);
        assert_eq!(
            listed_ids(&document),
            sorted(vec![fixture.parent, fixture.nested, fixture.other]),
            "{document}"
        );
        assert_eq!(document["scope"], fixture.scope(3, json!({"nested": true})));

        let search = fixture.json_in(
            &env,
            &[
                "search",
                "--keyword",
                "markersubagent",
                "--kinds",
                "all",
                "--nested",
                "--include-active",
            ],
        );
        assert_eq!(hit_pairs(&search), expected_nested_hits(fixture));
    }
}

#[test]
fn the_active_parent_without_nested_still_leaves_only_the_other_top_level_session() {
    for fixture in FIXTURES {
        let env = [(fixture.active_variable, fixture.parent)];
        let document = fixture.json_in(&env, &["sessions"]);
        assert_eq!(listed_ids(&document), [fixture.other], "{document}");
        assert_eq!(
            document["scope"],
            fixture.scope(1, json!({"active_excluded": true}))
        );
    }
}
