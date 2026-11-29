use assert_cmd::Command;
use serde_json::Value;

mod common;

use common::scrubbed_command;

struct Fixture {
    harness: &'static str,
    root: &'static str,
    active_variable: &'static str,
    parent: &'static str,
    nested: &'static str,
    other: &'static str,
    nested_entries: &'static [&'static str],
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
    project_a: "/Users/me/proj-a",
    project_b: "/Users/me/proj-b",
};

const FIXTURES: [&Fixture; 2] = [&PI, &CLAUDE_CODE];

const ALL_KINDS: &str = "user, assistant, thinking, tool_call, tool_result, custom_message";

impl Fixture {
    fn command(&self) -> Command {
        let mut command = scrubbed_command();
        command.args(["--harness", self.harness, "--root", self.root]);
        command
    }

    fn run(&self, args: &[&str]) -> String {
        self.run_in(&[], args)
    }

    fn run_in(&self, env: &[(&str, &str)], args: &[&str]) -> String {
        let mut command = self.command();
        for (name, value) in env {
            command.env(name, value);
        }
        let output = command
            .args(args)
            .assert()
            .success()
            .stderr("")
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut all = vec!["--format", "json"];
        all.extend_from_slice(args);
        serde_json::from_str(&self.run(&all)).unwrap()
    }
}

fn assert_selected_sessions(report: &Value, expected: &[&str]) {
    let mut actual: Vec<_> = report["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["session_id"].as_str().unwrap())
        .collect();
    actual.sort_unstable();
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(actual, expected, "{report}");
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
            let mut args = vec!["--format", "json", "sessions", "--project", value];
            if with_nested {
                args.push("--nested");
            }
            let report: Value =
                serde_json::from_str(&fixture.run_in(&[("HOME", "/Users/me")], &args)).unwrap();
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
            let mut args = vec![
                "--format",
                "json",
                "sessions",
                "--nested",
                "--project",
                "/Users/me/proj-*",
            ];
            for &project in &excluded {
                args.extend(["--exclude-project", project]);
            }
            let report: Value =
                serde_json::from_str(&fixture.run_in(&[("HOME", "/Users/me")], &args)).unwrap();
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
            let mut args = vec![
                "--format",
                "json",
                "sessions",
                "--nested",
                "--exclude-project",
                excluded,
            ];
            if include_active {
                args.push("--include-active");
            }
            let env = [(fixture.active_variable, fixture.parent)];
            let report: Value = serde_json::from_str(&fixture.run_in(&env, &args)).unwrap();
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
        for command in [
            &["search", "--keyword", "harbor"][..],
            &["sessions"],
            &["tools"],
        ] {
            let run = |format| {
                let mut args = vec!["--format", format];
                args.extend_from_slice(command);
                args.extend([
                    "--project",
                    "~/proj-*",
                    "--exclude-project",
                    "/private/*",
                    "--exclude-project",
                    "~/proj-?",
                ]);
                fixture.run_in(&[("HOME", "/Users/me")], &args)
            };
            let json: Value = serde_json::from_str(&run("json")).unwrap();
            let toon: Value = toon_format::decode_default(&run("toon")).unwrap();
            assert_eq!(json, toon);
            assert_eq!(json["scope"]["project"], "/Users/me/proj-*");
            assert_eq!(
                json["scope"]["exclude_projects"],
                serde_json::json!(["/private/*", "/Users/me/proj-?"])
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
            let output = scrubbed_command()
                .env("PI_SESSION_ID", "does-not-match-the-file-id")
                .env("PI_SESSION_FILE", workers.join("./caller.jsonl"))
                .args(["--harness", "pi", "--format", "json", "--session-dir"])
                .arg(directory.path())
                .args(&command)
                .args(&options)
                .assert()
                .success()
                .stderr("")
                .get_output()
                .stdout
                .clone();
            let document: Value = serde_json::from_slice(&output).unwrap();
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
        std::fs::set_permissions(&nested, std::fs::Permissions::from_mode(0o000)).unwrap();
        let Err(reason) = std::fs::read_dir(&nested) else {
            eprintln!("skipped: this user can read files without read permission, as root can");
            return;
        };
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
        for args in [
            vec!["sessions", "--nested"],
            vec!["search", "--keyword", "harbor", "--nested"],
            vec!["sessions", "--session", &nested_id],
            vec!["show", &nested_id, "--around", anchor],
        ] {
            command()
                .args(args)
                .assert()
                .code(1)
                .stdout("")
                .stderr(format!("cannot read {}: {reason}\n", nested.display()));
        }
        std::fs::set_permissions(&nested, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
}

fn session_ids(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.split_once("  session "))
        .filter_map(|(_, rest)| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

#[test]
fn search_without_nested_finds_nothing_in_the_nested_transcript() {
    for fixture in FIXTURES {
        assert_eq!(
            fixture.run(&["search", "--keyword", "markersubagent", "--kinds", "all"]),
            format!(
                "No matches in {ALL_KINDS}.\nScope: 2 sessions; harness {}.\n",
                fixture.harness
            ),
            "{}",
            fixture.harness
        );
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
fn search_with_nested_finds_the_marker_under_the_nested_id_and_says_so_in_scope() {
    for fixture in FIXTURES {
        let output = fixture.run(&[
            "search",
            "--keyword",
            "markersubagent",
            "--kinds",
            "all",
            "--nested",
        ]);
        let ids = session_ids(&output);
        assert_eq!(
            ids,
            vec![fixture.nested; fixture.nested_entries.len()],
            "{output}"
        );
        assert!(
            output.ends_with(&format!(
                "Scope: 3 sessions; harness {}; nested sessions included.\n",
                fixture.harness
            )),
            "{output}"
        );
    }
}

#[test]
fn the_pi_transcript_directly_under_a_project_folder_stays_unfound_with_nested() {
    let output = PI.run(&[
        "search",
        "--keyword",
        "markeroldsubagent",
        "--kinds",
        "all",
        "--nested",
    ]);
    assert_eq!(
        output,
        format!(
            "No matches in {ALL_KINDS}.\nScope: 3 sessions; harness pi; nested sessions included.\n"
        )
    );
}

#[test]
fn sessions_with_nested_lists_the_nested_session_beside_its_parent() {
    for fixture in FIXTURES {
        let output = fixture.run(&["sessions", "--nested"]);
        let ids = session_ids(&output);
        assert_eq!(ids.len(), 3, "{output}");
        assert!(ids.contains(&fixture.parent.to_string()), "{output}");
        assert!(ids.contains(&fixture.nested.to_string()), "{output}");
        assert!(ids.contains(&fixture.other.to_string()), "{output}");
        assert!(
            output.ends_with(&format!(
                "3 sessions with entries.\nScope: 3 sessions; harness {}; nested sessions included.\n",
                fixture.harness
            )),
            "{output}"
        );
    }
}

#[test]
fn sessions_without_nested_lists_only_the_top_level_sessions() {
    for fixture in FIXTURES {
        let output = fixture.run(&["sessions"]);
        let mut ids = session_ids(&output);
        ids.sort();
        let mut expected = vec![fixture.parent.to_string(), fixture.other.to_string()];
        expected.sort();
        assert_eq!(ids, expected, "{output}");
        assert!(!output.contains("nested"), "{output}");
    }
}

#[test]
fn show_opens_the_nested_session_around_the_hit_entry() {
    for fixture in FIXTURES {
        for entry in fixture.nested_entries {
            let output = fixture.run(&["show", fixture.nested, "--around", entry]);
            assert!(
                output.starts_with(&format!(
                    "Session {} around entry {entry}\n",
                    fixture.nested
                )),
                "{output}"
            );
            assert!(output.contains("markersubagent"), "{output}");
        }
    }
}

#[test]
fn json_show_opens_the_nested_session_around_the_hit_entry() {
    for fixture in FIXTURES {
        let anchor = fixture.nested_entries[0];
        let document = fixture.json(&["show", fixture.nested, "--around", anchor]);
        assert_eq!(document["session_id"], fixture.nested);
        assert_eq!(document["anchor_id"], anchor);
        let entries = document["entries"].as_array().unwrap();
        assert_eq!(entries.len(), fixture.nested_entries.len());
        assert!(entries.iter().any(|entry| {
            entry["id"] == anchor
                && entry["blocks"][0]["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("markersubagent"))
        }));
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
        assert_eq!(document["scope"]["nested"], true);
        assert_eq!(document["scope"]["sessions"], 3);
    }
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

#[test]
fn session_option_accepts_a_nested_id_without_nested() {
    for fixture in FIXTURES {
        let output = fixture.run(&["sessions", "--session", fixture.nested]);
        assert_eq!(session_ids(&output), vec![fixture.nested], "{output}");
        assert!(
            output.ends_with(&format!(
                "1 session with entries.\nScope: 1 session; harness {}; session {}.\n",
                fixture.harness, fixture.nested
            )),
            "{output}"
        );
    }
}

#[test]
fn session_option_accepts_a_nested_id_with_nested_and_adds_nothing() {
    for fixture in FIXTURES {
        let output = fixture.run(&["sessions", "--session", fixture.nested, "--nested"]);
        assert_eq!(session_ids(&output), vec![fixture.nested], "{output}");
        assert!(
            output.ends_with(&format!(
                "Scope: 1 session; harness {}; session {}; nested sessions included.\n",
                fixture.harness, fixture.nested
            )),
            "{output}"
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
        let without = fixture.run(&["sessions", "--session", fixture.parent]);
        assert_eq!(session_ids(&without), vec![fixture.parent], "{without}");
        assert!(
            without.ends_with(&format!(
                "Scope: 1 session; harness {}; session {}.\n",
                fixture.harness, fixture.parent
            )),
            "{without}"
        );

        let with = fixture.run(&["sessions", "--session", fixture.parent, "--nested"]);
        assert_eq!(
            sorted(session_ids(&with)),
            sorted(vec![fixture.parent.to_string(), fixture.nested.to_string()]),
            "{with}"
        );
        assert!(
            with.ends_with(&format!(
                "Scope: 2 sessions; harness {}; session {}; nested sessions included.\n",
                fixture.harness, fixture.parent
            )),
            "{with}"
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
        let output = fixture.run(&["sessions", "--project", fixture.project_a, "--nested"]);
        assert_eq!(
            sorted(session_ids(&output)),
            sorted(vec![fixture.parent.to_string(), fixture.nested.to_string()]),
            "{output}"
        );
        assert!(
            output.ends_with(&format!(
                "Scope: 2 sessions; harness {}; project {}; nested sessions included.\n",
                fixture.harness, fixture.project_a
            )),
            "{output}"
        );
    }
}

#[test]
fn project_with_nested_leaves_out_the_nested_sessions_of_other_projects() {
    for fixture in FIXTURES {
        let output = fixture.run(&["sessions", "--project", fixture.project_b, "--nested"]);
        assert_eq!(session_ids(&output), vec![fixture.other], "{output}");
        assert!(
            output.ends_with(&format!(
                "Scope: 1 session; harness {}; project {}; nested sessions included.\n",
                fixture.harness, fixture.project_b
            )),
            "{output}"
        );

        let search = fixture.run(&[
            "search",
            "--keyword",
            "markersubagent",
            "--kinds",
            "all",
            "--project",
            fixture.project_b,
            "--nested",
        ]);
        assert!(search.starts_with("No matches"), "{search}");
    }
}

#[test]
fn the_active_parent_takes_its_nested_sessions_out_with_it() {
    for fixture in FIXTURES {
        let env = [(fixture.active_variable, fixture.parent)];
        let output = fixture.run_in(&env, &["sessions", "--nested"]);
        assert_eq!(session_ids(&output), vec![fixture.other], "{output}");
        assert!(
            output.ends_with(&format!(
                "Scope: 1 session; harness {}; nested sessions included; active session excluded.\n",
                fixture.harness
            )),
            "{output}"
        );

        let search = fixture.run_in(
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
        assert!(search.starts_with("No matches"), "{search}");
    }
}

#[test]
fn include_active_brings_the_active_parent_and_its_nested_sessions_back() {
    for fixture in FIXTURES {
        let env = [(fixture.active_variable, fixture.parent)];
        let output = fixture.run_in(&env, &["sessions", "--nested", "--include-active"]);
        assert_eq!(
            sorted(session_ids(&output)),
            sorted(vec![
                fixture.parent.to_string(),
                fixture.nested.to_string(),
                fixture.other.to_string()
            ]),
            "{output}"
        );
        assert!(
            output.ends_with(&format!(
                "Scope: 3 sessions; harness {}; nested sessions included.\n",
                fixture.harness
            )),
            "{output}"
        );

        let document = serde_json::from_str::<Value>(&fixture.run_in(
            &env,
            &[
                "--format",
                "json",
                "search",
                "--keyword",
                "markersubagent",
                "--kinds",
                "all",
                "--nested",
                "--include-active",
            ],
        ))
        .unwrap();
        assert_eq!(hit_pairs(&document), expected_nested_hits(fixture));
    }
}

#[test]
fn the_active_parent_without_nested_still_leaves_only_the_other_top_level_session() {
    for fixture in FIXTURES {
        let env = [(fixture.active_variable, fixture.parent)];
        let output = fixture.run_in(&env, &["sessions"]);
        assert_eq!(session_ids(&output), vec![fixture.other], "{output}");
        assert!(
            output.ends_with(&format!(
                "Scope: 1 session; harness {}; active session excluded.\n",
                fixture.harness
            )),
            "{output}"
        );
    }
}
