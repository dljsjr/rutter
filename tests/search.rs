use serde_json::json;

mod common;

use common::scrubbed_command;

#[test]
fn json_search_prints_the_exact_versioned_fixture_report() {
    scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "search",
            "--keyword",
            "harbor",
            "--limit",
            "2",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(concat!(
            "{\n",
            "  \"schema_version\": 1,\n",
            "  \"hits\": [\n",
            "    {\n",
            "      \"session_id\": \"aaaaaaaa-0000-4000-8000-000000000001\",\n",
            "      \"entry_id\": \"a13\",\n",
            "      \"timestamp\": \"2026-01-02T09:00:03.000Z\",\n",
            "      \"kind\": \"user\",\n",
            "      \"score\": 2.08,\n",
            "      \"snippet\": \"Twin harbor signal.\"\n",
            "    },\n",
            "    {\n",
            "      \"session_id\": \"bbbbbbbb-0000-4000-8000-000000000002\",\n",
            "      \"entry_id\": \"b3\",\n",
            "      \"timestamp\": \"2026-01-02T09:00:03.000Z\",\n",
            "      \"kind\": \"user\",\n",
            "      \"score\": 2.08,\n",
            "      \"snippet\": \"Twin harbor signal.\"\n",
            "    }\n",
            "  ],\n",
            "  \"total\": 3,\n",
            "  \"searched\": [\n",
            "    \"user\",\n",
            "    \"assistant\"\n",
            "  ],\n",
            "  \"not_searched\": [\n",
            "    {\n",
            "      \"kind\": \"thinking\",\n",
            "      \"count\": 1\n",
            "    },\n",
            "    {\n",
            "      \"kind\": \"tool_call\",\n",
            "      \"count\": 1\n",
            "    },\n",
            "    {\n",
            "      \"kind\": \"tool_result\",\n",
            "      \"count\": 1\n",
            "    },\n",
            "    {\n",
            "      \"kind\": \"custom_message\",\n",
            "      \"count\": 1\n",
            "    }\n",
            "  ],\n",
            "  \"scope\": {\n",
            "    \"sessions\": 2,\n",
            "    \"harness\": \"pi\",\n",
            "    \"project\": null,\n",
            "    \"exclude_projects\": [],\n",
            "    \"session\": null,\n",
            "    \"since\": null,\n",
            "    \"until\": null,\n",
            "    \"nested\": false,\n",
            "    \"active_excluded\": false\n",
            "  }\n",
            "}\n",
        ));
}

#[test]
fn toon_search_prints_the_exact_versioned_fixture_report() {
    scrubbed_command()
        .args([
            "--root", "fixtures/sessions", "search", "--keyword", "harbor", "--limit", "2",
            "--format", "toon",
        ])
        .assert()
        .success()
        .stderr("")
        .stdout(concat!(
            "schema_version: 1\n",
            "hits[2]{session_id,entry_id,timestamp,kind,score,snippet}:\n",
            "  aaaaaaaa-0000-4000-8000-000000000001,a13,\"2026-01-02T09:00:03.000Z\",user,2.08,Twin harbor signal.\n",
            "  bbbbbbbb-0000-4000-8000-000000000002,b3,\"2026-01-02T09:00:03.000Z\",user,2.08,Twin harbor signal.\n",
            "total: 3\n",
            "searched[2]: user,assistant\n",
            "not_searched[4]{kind,count}:\n",
            "  thinking,1\n",
            "  tool_call,1\n",
            "  tool_result,1\n",
            "  custom_message,1\n",
            "scope:\n",
            "  sessions: 2\n",
            "  harness: pi\n",
            "  project: null\n",
            "  exclude_projects: []\n",
            "  session: null\n",
            "  since: null\n",
            "  until: null\n",
            "  nested: false\n",
            "  active_excluded: false\n",
        ));
}

#[test]
fn json_search_limits_hits_without_changing_the_total() {
    for limit in [1, 2, 20] {
        let document: serde_json::Value = serde_json::from_str(&search_keyword_with_options(
            "garden",
            &["--format", "json", "--limit", &limit.to_string()],
        ))
        .unwrap();
        assert_eq!(document["hits"].as_array().unwrap().len(), limit.min(4));
        assert_eq!(document["total"], 4);
        assert_eq!(document["searched"], json!(["user", "assistant"]));
    }
}

#[test]
fn json_search_keeps_zero_counts_for_every_unsearched_conversation_kind() {
    let document: serde_json::Value = serde_json::from_str(&search_keyword_with_options(
        "beacon",
        &["--format", "json", "--kinds", "tool_result"],
    ))
    .unwrap();
    assert_eq!(document["searched"], json!(["tool_result"]));
    assert_eq!(document["total"], 2);
    assert_eq!(
        document["not_searched"],
        json!([
            {"kind":"user", "count":0},
            {"kind":"assistant", "count":0},
            {"kind":"thinking", "count":0},
            {"kind":"tool_call", "count":1},
            {"kind":"custom_message", "count":0}
        ])
    );
}

#[test]
fn json_search_including_all_kinds_has_an_empty_unsearched_array() {
    let document: serde_json::Value = serde_json::from_str(&search_keyword_with_options(
        "harbor",
        &["--format", "json", "--kinds", "all"],
    ))
    .unwrap();
    assert_eq!(document["hits"].as_array().unwrap().len(), 7);
    assert_eq!(document["total"], 7);
    assert_eq!(
        document["searched"],
        json!([
            "user",
            "assistant",
            "thinking",
            "tool_call",
            "tool_result",
            "custom_message"
        ])
    );
    assert_eq!(document["not_searched"], json!([]));
}

#[test]
fn json_search_scope_keeps_the_project_and_normalized_time_bounds() {
    let document: serde_json::Value = serde_json::from_str(&search_keyword_with_options(
        "harbor",
        &[
            "--format",
            "json",
            "--project",
            "/Users/me/proj-b",
            "--since",
            "2026-01-02T10:00:03+01:00",
            "--until",
            "2026-01-02T10:00:07+01:00",
        ],
    ))
    .unwrap();
    assert_eq!(document["total"], 2);
    assert_eq!(
        document["scope"],
        json!({
            "sessions":1, "harness":"pi", "project":"/Users/me/proj-b", "exclude_projects":[], "session":null,
            "since":"2026-01-02T09:00:03.000Z", "until":"2026-01-02T09:00:07.000Z",
            "nested":false, "active_excluded":false
        })
    );
}

#[test]
fn json_search_scope_names_the_selected_session() {
    let session_id = "aaaaaaaa-0000-4000-8000-000000000001";
    let document: serde_json::Value = serde_json::from_str(&search_keyword_with_options(
        "harbor",
        &["--format", "json", "--session", session_id],
    ))
    .unwrap();
    assert_eq!(document["total"], 1);
    assert_eq!(document["hits"][0]["session_id"], session_id);
    assert_eq!(
        document["scope"],
        json!({
            "sessions":1, "harness":"pi", "project":null, "exclude_projects":[], "session":session_id,
            "since":null, "until":null, "nested":false, "active_excluded":false
        })
    );
}

#[test]
fn json_search_scope_reports_when_the_active_session_was_excluded() {
    let output = scrubbed_command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "search",
            "--keyword",
            "harbor",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(document["total"], 1);
    assert_eq!(
        document["scope"],
        json!({
            "sessions":1, "harness":"pi", "project":null, "exclude_projects":[], "session":null,
            "since":null, "until":null, "nested":false, "active_excluded":true
        })
    );
}

#[test]
fn json_search_with_zero_sessions_keeps_empty_hits_zero_counts_and_scope() {
    let empty_path = tempfile::tempdir().unwrap();
    let output = scrubbed_command()
        .env("PATH", empty_path.path())
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "search",
            "--keyword",
            "harbor",
            "--project",
            "/no-sessions",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(
        document,
        json!({
            "schema_version":1,
            "hits":[],
            "total":0,
            "searched":["user", "assistant"],
            "not_searched":[
                {"kind":"thinking", "count":0},
                {"kind":"tool_call", "count":0},
                {"kind":"tool_result", "count":0},
                {"kind":"custom_message", "count":0}
            ],
            "scope":{
                "sessions":0, "harness":"pi", "project":"/no-sessions", "exclude_projects":[], "session":null,
                "since":null, "until":null, "nested":false, "active_excluded":false
            }
        })
    );
}

#[test]
fn json_search_reports_claude_code_hits_counts_and_harness() {
    let output = scrubbed_command()
        .args([
            "--harness",
            "claude-code",
            "--root",
            "fixtures/claude-code/projects",
            "--format",
            "json",
            "search",
            "--keyword",
            "harbor",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    let document: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(document["total"], 4);
    let hits = document["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 4);
    let mut coordinates: Vec<_> = hits
        .iter()
        .map(|hit| {
            (
                hit["session_id"].as_str().unwrap(),
                hit["entry_id"].as_str().unwrap(),
            )
        })
        .collect();
    coordinates.sort();
    assert_eq!(
        coordinates,
        [
            ("11111111-0000-4000-8000-000000000001", "a01"),
            ("11111111-0000-4000-8000-000000000001", "a12"),
            ("11111111-0000-4000-8000-000000000001", "a20"),
            ("22222222-0000-4000-8000-000000000002", "b01"),
        ]
    );
    assert_eq!(
        document["not_searched"],
        json!([
            {"kind":"thinking", "count":2},
            {"kind":"tool_call", "count":1},
            {"kind":"tool_result", "count":2},
            {"kind":"custom_message", "count":1}
        ])
    );
    assert_eq!(
        document["scope"],
        json!({
            "sessions":2, "harness":"claude-code", "project":null, "exclude_projects":[], "session":null,
            "since":null, "until":null, "nested":false, "active_excluded":false
        })
    );
}

#[test]
fn toon_search_decodes_to_the_same_json_for_both_harnesses_and_empty_results() {
    for (harness, root) in [
        ("pi", "fixtures/sessions"),
        ("claude-code", "fixtures/claude-code/projects"),
    ] {
        for options in [
            vec![],
            vec!["--kinds", "all"],
            vec!["--project", "/no-sessions"],
        ] {
            let run = |format| {
                scrubbed_command()
                    .args([
                        "--harness",
                        harness,
                        "--root",
                        root,
                        "--format",
                        format,
                        "search",
                        "--keyword",
                        "harbor",
                    ])
                    .args(&options)
                    .assert()
                    .success()
                    .stderr("")
                    .get_output()
                    .stdout
                    .clone()
            };
            let json: serde_json::Value = serde_json::from_slice(&run("json")).unwrap();
            let toon: serde_json::Value =
                toon_format::decode_default(std::str::from_utf8(&run("toon")).unwrap()).unwrap();
            assert_eq!(toon, json, "{harness} {options:?}");
        }
    }
}

#[test]
fn json_search_errors_stay_plain_text_on_stderr_without_stdout() {
    scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "--format",
            "json",
            "search",
            "--keyword",
            "harbor",
            "--session",
            "missing-id",
        ])
        .assert()
        .code(1)
        .stdout("")
        .stderr("session missing-id not found\n");
}

#[test]
fn json_search_hits_keep_the_text_rank_coordinates_rounded_scores_and_snippets() {
    for keyword in ["harbor", "garden", "lighthouse", "fullwidth"] {
        let text = search(keyword);
        let document: serde_json::Value =
            serde_json::from_str(&search_keyword_with_options(keyword, &["--format", "json"]))
                .unwrap();
        let hits = document["hits"].as_array().unwrap();
        let lines: Vec<_> = text
            .lines()
            .filter(|line| line.contains("  entry "))
            .collect();
        let snippets: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("    "))
            .collect();
        assert_eq!(lines.len(), hits.len());
        assert_eq!(snippets.len(), hits.len());
        for (index, ((hit, line), snippet)) in hits.iter().zip(lines).zip(snippets).enumerate() {
            let score: f64 = line.split("  score ").nth(1).unwrap().parse().unwrap();
            assert_eq!(hit["score"].as_f64().unwrap(), score);
            assert_eq!(hit["snippet"], snippet);
            assert_eq!(
                line,
                format!(
                    "{}. {}  {}  session {}  entry {}  score {:.2}",
                    index + 1,
                    hit["timestamp"].as_str().unwrap(),
                    hit["kind"].as_str().unwrap(),
                    hit["session_id"].as_str().unwrap(),
                    hit["entry_id"].as_str().unwrap(),
                    score
                )
            );
        }
    }
}

fn search(keyword: &str) -> String {
    let output = crate::scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            keyword,
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn default_beacon_reports_matches_in_unsearched_kinds() {
    assert_eq!(
        search("beacon"),
        "No matches in user, assistant.\nNot searched: thinking 0, tool_call 1, tool_result 2, custom_message 0.\nScope: 2 sessions; harness pi.\n"
    );
}

#[test]
fn default_harbor_reports_three_hits_and_unsearched_counts() {
    let output = search("harbor");
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        3
    );
    assert!(output.ends_with("3 matches in user, assistant.\nNot searched: thinking 1, tool_call 1, tool_result 1, custom_message 1.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn included_tool_results_report_beacon_hits_and_other_counts() {
    let output = search_keyword_with_options("beacon", &["--kinds", "tool_result"]);
    let hits: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|line| line.contains("  tool_result  ")));
    assert!(output.ends_with("2 matches in tool_result.\nNot searched: user 0, assistant 0, thinking 0, tool_call 1, custom_message 0.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn all_kinds_harbor_reports_seven_hits_without_unsearched_line() {
    let output = search_keyword_with_options("harbor", &["--kinds", "all"]);
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        7
    );
    assert!(output.ends_with(
        "7 matches in user, assistant, thinking, tool_call, tool_result, custom_message.\nScope: 2 sessions; harness pi.\n"
    ));
    assert!(!output.contains("Not searched:"));
}

#[test]
fn all_except_tools_harbor_reports_five_hits_and_tool_counts() {
    let output = search_keyword_with_options(
        "harbor",
        &["--kinds", "all", "--exclude", "tool_call,tool_result"],
    );
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        5
    );
    assert!(output.ends_with("5 matches in user, assistant, thinking, custom_message.\nNot searched: tool_call 1, tool_result 1.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn one_excluded_kind_is_reported_on_its_own() {
    let output =
        search_keyword_with_options("harbor", &["--kinds", "all", "--exclude", "thinking"]);
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        6
    );
    assert!(output.ends_with("6 matches in user, assistant, tool_call, tool_result, custom_message.\nNot searched: thinking 1.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn unsearched_count_requires_every_term_in_one_block() {
    assert_eq!(
        search("harbor beacon"),
        "No matches in user, assistant.\nNot searched: thinking 0, tool_call 1, tool_result 1, custom_message 0.\nScope: 2 sessions; harness pi.\n"
    );
}

#[test]
fn unsearched_counts_normalize_uppercase_query() {
    assert_eq!(search("HARBOR"), search("harbor"));
}

#[test]
fn each_new_kind_is_individually_searchable() {
    for (kind, marker) in [
        ("thinking", "markerthinking"),
        ("tool_call", "markertoolcall"),
        ("tool_result", "markertoolresult"),
        ("custom_message", "markercustommessage"),
    ] {
        let output = search_keyword_with_options(marker, &["--kinds", kind]);
        let hits: Vec<_> = output
            .lines()
            .filter(|line| line.contains("  entry "))
            .collect();
        assert_eq!(hits.len(), 1, "{kind}: {output}");
        assert!(hits[0].contains(&format!("  {kind}  ")), "{output}");
        assert_eq!(output.lines().next(), Some(hits[0]));
    }
}

#[test]
fn tool_call_snippet_shows_name_and_json_arguments() {
    let output = search_keyword_with_options("markertoolcall", &["--kinds", "tool_call"]);
    assert!(
        output.contains("\n    read {\"path\":\"markertoolcall\"}\n"),
        "{output}"
    );
}

#[test]
fn all_does_not_search_opt_in_kinds_or_subagent_transcripts() {
    for marker in [
        "markersystem",
        "markerbash",
        "markercompaction",
        "markerbranchsummary",
        "markersubagent",
        "markeroldsubagent",
    ] {
        assert_eq!(
            search_keyword_with_options(marker, &["--kinds", "all"]),
            "No matches in user, assistant, thinking, tool_call, tool_result, custom_message.\nScope: 2 sessions; harness pi.\n",
            "{marker}"
        );
    }
}

#[test]
fn custom_marker_only_matches_conversation_custom_message() {
    let output = search_keyword_with_options("markercustom", &["--kinds", "all"]);
    let hits: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].contains("  custom_message  "));
    assert!(hits[0].contains("  entry a9  "));
    assert!(!output.contains("  entry a10  "));
    assert!(output.ends_with(
        "1 match in user, assistant, thinking, tool_call, tool_result, custom_message.\nScope: 2 sessions; harness pi.\n"
    ));
}

#[test]
fn default_search_counts_an_unsearched_conversation_marker() {
    assert_eq!(
        search("markertoolresult"),
        "No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 1, custom_message 0.\nScope: 2 sessions; harness pi.\n"
    );
}

#[test]
fn unsearched_counts_normalize_block_text_with_nfkc_and_lowercase() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("session.jsonl"), "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"toolResult\",\"content\":\"ＨＡＲＢＯＲ\"}}\n").unwrap();
    let output = crate::scrubbed_command()
        .arg("--root")
        .arg(root.path())
        .args(["search", "--keyword", "harbor"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        "No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 1, custom_message 0.\nScope: 1 session; harness pi.\n"
    );
}

#[test]
fn unsearched_blocks_do_not_change_rank_statistics() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("session.jsonl");
    let user = "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"user\",\"content\":\"harbor\"}}\n";
    let tool = "{\"type\":\"message\",\"id\":\"b\",\"timestamp\":\"2026-01-01T00:00:01Z\",\"message\":{\"role\":\"toolResult\",\"content\":\"harbor harbor harbor and much more text\"}}\n";
    let run = || {
        let output = crate::scrubbed_command()
            .arg("--root")
            .arg(root.path())
            .args(["search", "--keyword", "harbor"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    };
    std::fs::write(&file, user).unwrap();
    let before = run();
    std::fs::write(&file, format!("{user}{tool}")).unwrap();
    let after = run();
    assert_eq!(before.lines().next(), after.lines().next());
    assert!(
        after
            .ends_with("Not searched: thinking 0, tool_call 0, tool_result 1, custom_message 0.\nScope: 1 session; harness pi.\n")
    );
}

#[test]
fn limit_keeps_two_hits_and_reports_the_total() {
    let output = crate::scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "garden",
            "--limit",
            "2",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    assert_eq!(
        text.lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        2
    );
    assert!(text.ends_with("Showing 2 of 4 matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn every_query_term_must_match_the_same_block() {
    let output = search("shared garden");
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        1
    );
    assert!(output.contains("  entry a2  "));
    assert!(output.ends_with("1 match in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn repeated_terms_produce_the_same_output() {
    assert_eq!(search("garden garden"), search("garden"));
}

#[test]
fn equal_score_and_timestamp_hits_are_ordered_by_session_id() {
    let output = search("twin harbor");
    let entries: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("session aaaaaaaa-0000-4000-8000-000000000001  entry a13"));
    assert!(entries[1].contains("session bbbbbbbb-0000-4000-8000-000000000002  entry b3"));
}

#[test]
fn equal_score_hits_in_one_session_are_newest_first() {
    let output = search("echo valley");
    let entries: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("  entry a15  "));
    assert!(entries[1].contains("  entry a14  "));
}

#[test]
fn orchard_matches_lowercase_and_uppercase_blocks() {
    let output = search("orchard");
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  entry "))
            .count(),
        2
    );
    assert!(output.contains("  entry a5  "));
    assert!(output.contains("  entry b1  "));
}

#[test]
fn fullwidth_queries_match_and_snippet_starts_at_original_text() {
    for keyword in ["fullwidth", "ＦＵＬＬＷＩＤＴＨ"] {
        let output = search(keyword);
        assert_eq!(
            output
                .lines()
                .filter(|line| line.contains("  entry "))
                .count(),
            1
        );
        assert!(output.contains("  entry a5  "));
        assert!(output.contains("\n    Shared orchard ＦＵＬＬＷＩＤＴＨ.\n"));
    }
}

#[test]
fn unicode_case_variants_find_ecole() {
    for keyword in ["école", "ÉCOLE"] {
        let output = search(keyword);
        assert_eq!(
            output
                .lines()
                .filter(|line| line.contains("  entry "))
                .count(),
            1
        );
        assert!(output.contains("  entry b6  "));
    }
}

#[test]
fn long_lighthouse_snippet_has_ellipses_at_both_ends() {
    let output = search("lighthouse");
    assert!(output.contains("  entry b5  "));
    let snippet = output
        .lines()
        .find(|line| line.starts_with("    "))
        .unwrap();
    assert!(snippet.starts_with("    …"));
    assert!(snippet.ends_with('…'));
    assert!(snippet.contains("lighthouse"));
}

#[test]
fn excluded_marker_words_produce_no_matches() {
    for (marker, counts) in [
        (
            "markertoolresult",
            "thinking 0, tool_call 0, tool_result 1, custom_message 0",
        ),
        (
            "markerthinking",
            "thinking 1, tool_call 0, tool_result 0, custom_message 0",
        ),
        (
            "markertoolcall",
            "thinking 0, tool_call 1, tool_result 0, custom_message 0",
        ),
        (
            "markercustommessage",
            "thinking 0, tool_call 0, tool_result 0, custom_message 1",
        ),
        (
            "markersystem",
            "thinking 0, tool_call 0, tool_result 0, custom_message 0",
        ),
        (
            "markerbash",
            "thinking 0, tool_call 0, tool_result 0, custom_message 0",
        ),
        (
            "markercustom",
            "thinking 0, tool_call 0, tool_result 0, custom_message 1",
        ),
        (
            "markercompaction",
            "thinking 0, tool_call 0, tool_result 0, custom_message 0",
        ),
        (
            "markerbranchsummary",
            "thinking 0, tool_call 0, tool_result 0, custom_message 0",
        ),
        (
            "markersubagent",
            "thinking 0, tool_call 0, tool_result 0, custom_message 0",
        ),
        (
            "markeroldsubagent",
            "thinking 0, tool_call 0, tool_result 0, custom_message 0",
        ),
    ] {
        assert_eq!(
            search(marker),
            format!(
                "No matches in user, assistant.\nNot searched: {counts}.\nScope: 2 sessions; harness pi.\n"
            ),
            "{marker}"
        );
    }
}

#[test]
fn first_hit_line_has_exact_fields_and_two_decimal_score() {
    use predicates::prelude::*;
    let output = search("shared garden");
    let line = output.lines().next().unwrap();
    let pattern = predicate::str::is_match(r"^1\. 2026-01-01T09:00:02\.000Z  user  session aaaaaaaa-0000-4000-8000-000000000001  entry a2  score [0-9]+\.[0-9]{2}$").unwrap();
    assert!(pattern.eval(line), "{line}");
}

#[test]
fn empty_root_reports_the_directory_and_exits_one() {
    let root = tempfile::tempdir().unwrap();
    let output = crate::scrubbed_command()
        .arg("--root")
        .arg(root.path())
        .args(["search", "--keyword", "garden"])
        .assert()
        .code(1)
        .get_output()
        .stderr
        .clone();
    assert_eq!(
        String::from_utf8(output).unwrap(),
        format!("no session files under {}\n", root.path().display())
    );
}

#[test]
fn equal_hits_in_one_session_are_ordered_by_entry_id() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("plain.jsonl"), concat!(
        "{\"type\":\"message\",\"id\":\"z\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"user\",\"content\":\"same text\"}}\n",
        "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"user\",\"content\":\"same text\"}}\n"
    )).unwrap();
    let output = crate::scrubbed_command()
        .arg("--root")
        .arg(root.path())
        .args(["search", "--keyword", "same"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).unwrap();
    let entries: Vec<_> = text
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("session plain  entry a  "));
    assert!(entries[1].contains("session plain  entry z  "));
}

#[test]
fn tied_hits_in_one_entry_show_the_snippet_of_each_block_in_block_order() {
    let directory = tempfile::tempdir().unwrap();
    let line = serde_json::json!({
        "type":"message", "id":"entry", "timestamp":"2026-01-01T00:00:00.000Z",
        "message":{"role":"user", "content":[
            {"type":"text", "text":"same orchard A"},
            {"type":"text", "text":"same orchard B"}
        ]}
    });
    std::fs::write(directory.path().join("s.jsonl"), line.to_string()).unwrap();
    let stdout = scrubbed_command()
        .args(["--format", "json", "--session-dir"])
        .arg(directory.path())
        .args(["search", "--keyword", "orchard"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(report["total"], 2);
    assert_eq!(report["hits"][0]["snippet"], "same orchard A");
    assert_eq!(report["hits"][1]["snippet"], "same orchard B");
}

#[test]
fn garden_hits_are_ordered_by_score_then_newest_timestamp() {
    let output = search("garden");
    let entries: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .collect();
    assert_eq!(entries.len(), 4);
    for (line, entry) in entries.iter().zip(["a4", "a2", "a3", "a1"]) {
        assert!(line.contains(&format!("  entry {entry}  ")), "{line}");
    }
    assert!(output.ends_with("4 matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn search_filters_blocks_before_ranking() {
    use rutter::block::Kind;
    let root = rutter::scope::Source {
        harness: rutter::harness::Harness::Pi,
        location: rutter::scope::Location::Root("fixtures/sessions".into()),
    };
    let query = rutter::query::Query::Keyword(rutter::rank::terms("garden").unwrap());
    let scope = rutter::scope::Scope {
        nested: false,
        target: rutter::scope::Target::All,
        exclude_projects: vec![],
        active: vec![],
        active_file: None,
    };
    let output = rutter::search::search(
        &root,
        &query,
        &[Kind::User],
        20,
        &scope,
        &rutter::time::TimeRange::default(),
        rutter::format::Format::Text,
    )
    .unwrap();
    assert!(output.contains("  user  "));
    assert!(!output.contains("  assistant  "));
}

fn search_with_options(options: &[&str]) -> String {
    search_keyword_with_options("garden", options)
}

fn search_keyword_with_options(keyword: &str, options: &[&str]) -> String {
    let output = crate::scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            keyword,
        ])
        .args(options)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn include_user_prints_only_user_garden_hits() {
    let output = search_with_options(&["--kinds", "user"]);
    assert!(output.contains("  entry a1  ") && output.contains("  entry a2  "));
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  user  "))
            .count(),
        2
    );
    assert!(!output.contains("  assistant  "));
    assert!(output.ends_with("2 matches in user.\nNot searched: assistant 2, thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn exclude_user_prints_only_assistant_garden_hits() {
    let output = search_with_options(&["--exclude", "user"]);
    assert!(output.contains("  entry a3  ") && output.contains("  entry a4  "));
    assert_eq!(
        output
            .lines()
            .filter(|line| line.contains("  assistant  "))
            .count(),
        2
    );
    assert!(!output.contains("  user  "));
    assert!(output.ends_with("2 matches in assistant.\nNot searched: user 2, thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"));
}

#[test]
fn include_all_keeps_default_hits_and_names_all_kinds() {
    let output = search_with_options(&["--kinds", "all"]);
    let hits: Vec<_> = output
        .lines()
        .filter(|line| line.contains("  entry "))
        .map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            (fields[2], fields[4], fields[6])
        })
        .collect();
    let session = "aaaaaaaa-0000-4000-8000-000000000001";
    assert_eq!(
        hits,
        [
            ("assistant", session, "a4"),
            ("user", session, "a2"),
            ("assistant", session, "a3"),
            ("user", session, "a1"),
        ]
    );
    assert!(output.ends_with(
        "4 matches in user, assistant, thinking, tool_call, tool_result, custom_message.\nScope: 2 sessions; harness pi.\n"
    ));
}

#[test]
fn include_thinking_has_no_matches_yet() {
    assert_eq!(
        search_with_options(&["--kinds", "thinking"]),
        "No matches in thinking.\nNot searched: user 2, assistant 2, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi.\n"
    );
}

#[test]
fn repeated_comma_separated_includes_match_default() {
    assert_eq!(
        search_with_options(&["--kinds", "user,assistant", "--kinds", "user"]),
        search("garden")
    );
}

#[test]
fn user_only_search_changes_user_garden_scores() {
    let default = search("garden");
    let user = search_with_options(&["--kinds", "user"]);
    for entry in ["a1", "a2"] {
        let score = |text: &str| {
            text.lines()
                .find(|line| line.contains(&format!("  entry {entry}  ")))
                .unwrap()
                .split("  score ")
                .nth(1)
                .unwrap()
                .to_owned()
        };
        assert_ne!(score(&default), score(&user));
    }
}

#[test]
fn invalid_selections_are_usage_errors_in_search() {
    for options in [
        vec!["--kinds", "user", "--exclude", "user"],
        vec!["--kinds", "nonsense"],
        vec!["--exclude", "all"],
    ] {
        scrubbed_command()
            .args([
                "--root",
                "fixtures/sessions",
                "search",
                "--keyword",
                "garden",
            ])
            .args(options)
            .assert()
            .code(2);
    }
}

#[test]
fn search_ends_with_the_number_of_selected_sessions() {
    assert!(search("harbor").ends_with("Scope: 2 sessions; harness pi.\n"));
}

#[test]
fn project_option_selects_its_sessions_and_states_the_absolute_path() {
    let output = search_keyword_with_options("harbor", &["--project", "/Users/me/proj-b"]);
    assert!(output.contains("2 matches in user, assistant.\n"));
    assert!(output.ends_with("Scope: 1 session; harness pi; project /Users/me/proj-b.\n"));
    assert!(!output.contains("session aaaaaaaa-0000-4000-8000-000000000001  entry"));
}

#[test]
fn session_option_selects_an_exact_id_and_states_it() {
    let output = search_keyword_with_options(
        "harbor",
        &["--session", "aaaaaaaa-0000-4000-8000-000000000001"],
    );
    assert!(output.contains("1 match in user, assistant.\n"));
    assert!(output.ends_with(
        "Scope: 1 session; harness pi; session aaaaaaaa-0000-4000-8000-000000000001.\n"
    ));
}

#[test]
fn active_session_is_excluded_by_default_and_reported() {
    use predicates::prelude::*;
    scrubbed_command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("1 match in user, assistant.\n").and(
                predicate::str::ends_with(
                    "Scope: 1 session; harness pi; active session excluded.\n",
                ),
            ),
        );
}

#[test]
fn include_active_searches_the_active_session_without_an_exclusion_clause() {
    use predicates::prelude::*;
    scrubbed_command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
            "--include-active",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("3 matches in user, assistant.\n").and(
                predicate::str::ends_with("Scope: 2 sessions; harness pi.\n"),
            ),
        );
}

#[test]
fn naming_the_active_session_searches_it_without_an_exclusion_clause() {
    use predicates::prelude::*;
    scrubbed_command()
        .env("PI_SESSION_ID", "aaaaaaaa-0000-4000-8000-000000000001")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
            "--session",
            "aaaaaaaa-0000-4000-8000-000000000001",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("1 match in user, assistant.\n").and(
                predicate::str::ends_with(
                    "Scope: 1 session; harness pi; session aaaaaaaa-0000-4000-8000-000000000001.\n",
                ),
            ),
        );
}

#[test]
fn project_without_sessions_succeeds_and_reports_zero_counts() {
    use predicates::prelude::*;
    let empty_path = tempfile::tempdir().unwrap();
    scrubbed_command()
        .env("PATH", empty_path.path())
        .args(["--root", "fixtures/sessions", "search", "--keyword", "harbor", "--project", "/no-sessions"])
        .assert().success().stdout(predicate::eq("No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 0 sessions; harness pi; project /no-sessions.\n")).stderr(predicate::str::is_empty());
}

#[test]
fn missing_session_is_a_runtime_error_without_stdout() {
    use predicates::prelude::*;
    scrubbed_command()
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
            "--session",
            "missing-id",
        ])
        .assert()
        .code(1)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::eq("session missing-id not found\n"));
}

#[test]
fn relative_project_uses_the_binary_working_directory() {
    use predicates::prelude::*;
    let root = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let cwd = work.path().canonicalize().unwrap();
    let project = cwd.join("project");
    let name = format!(
        "--{}--",
        project
            .to_str()
            .unwrap()
            .trim_start_matches('/')
            .replace(['/', '\\', ':'], "-")
    );
    let folder = root.path().join(name);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("relative.jsonl"), "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"message\":{\"role\":\"user\",\"content\":\"harbor\"}}\n").unwrap();
    scrubbed_command()
        .current_dir(&cwd)
        .arg("--root")
        .arg(root.path())
        .args([
            "search",
            "--keyword",
            "harbor",
            "--project",
            "./other/../project",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("1 match in user, assistant.\n").and(
                predicate::str::ends_with(format!(
                    "Scope: 1 session; harness pi; project {}.\n",
                    project.display()
                )),
            ),
        );
}

#[test]
fn since_option_filters_entries_and_states_the_utc_bound() {
    let output = search_keyword_with_options("harbor", &["--since", "2026-01-02T09:00:04Z"]);
    assert!(output.contains("1 match in user, assistant.\n"));
    assert!(output.contains("  entry b5  "));
    assert!(output.ends_with("Scope: 2 sessions; harness pi; since 2026-01-02T09:00:04.000Z.\n"));
}

#[test]
fn until_date_uses_the_system_zone_and_the_next_local_midnight() {
    use predicates::prelude::*;
    scrubbed_command()
        .env("TZ", "America/Chicago")
        .args([
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "garden",
            "--until",
            "2026-01-01",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("4 matches in user, assistant.\n").and(
                predicate::str::ends_with(
                    "Scope: 2 sessions; harness pi; until 2026-01-02T06:00:00.000Z.\n",
                ),
            ),
        );
}

#[test]
fn both_time_bounds_limit_hits_and_unsearched_counts() {
    let output = search_keyword_with_options(
        "harbor",
        &[
            "--since",
            "2026-01-02T09:00:03Z",
            "--until",
            "2026-01-02T09:00:07Z",
        ],
    );
    assert!(output.ends_with("3 matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi; since 2026-01-02T09:00:03.000Z; until 2026-01-02T09:00:07.000Z.\n"));
    assert!(
        output.contains("  entry a13  ")
            && output.contains("  entry b3  ")
            && output.contains("  entry b5  ")
    );
}

#[test]
fn same_local_date_bounds_cover_exactly_that_day() {
    use predicates::prelude::*;
    scrubbed_command()
        .env("TZ", "America/Chicago")
        .args(["--root", "fixtures/sessions", "search", "--keyword", "garden", "--since", "2026-01-01", "--until", "2026-01-01"])
        .assert().success().stdout(predicate::str::contains("4 matches in user, assistant.\n").and(predicate::str::ends_with("Scope: 2 sessions; harness pi; since 2026-01-01T06:00:00.000Z; until 2026-01-02T06:00:00.000Z.\n")));
}

#[test]
fn reversed_time_bounds_succeed_without_matches_but_keep_the_session_count() {
    let output = search_keyword_with_options(
        "harbor",
        &[
            "--since",
            "2026-01-03T00:00:00Z",
            "--until",
            "2026-01-01T00:00:00Z",
        ],
    );
    assert_eq!(
        output,
        "No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 2 sessions; harness pi; since 2026-01-03T00:00:00.000Z; until 2026-01-01T00:00:00.000Z.\n"
    );
}

#[test]
fn project_time_and_active_scope_clauses_are_reported_together() {
    use predicates::prelude::*;
    let empty_path = tempfile::tempdir().unwrap();
    scrubbed_command()
        .env("PI_SESSION_ID", "bbbbbbbb-0000-4000-8000-000000000002").env("PATH", empty_path.path())
        .args(["--root", "fixtures/sessions", "search", "--keyword", "harbor", "--project", "/Users/me/proj-b", "--since", "2026-01-02T00:00:00Z", "--until", "2026-01-03T00:00:00Z"])
        .assert().success().stdout(predicate::eq("No matches in user, assistant.\nNot searched: thinking 0, tool_call 0, tool_result 0, custom_message 0.\nScope: 0 sessions; harness pi; project /Users/me/proj-b; since 2026-01-02T00:00:00.000Z; until 2026-01-03T00:00:00.000Z; active session excluded.\n"));
}

fn tools_search(harness: &str, args: &[&str]) -> serde_json::Value {
    let output = scrubbed_command()
        .args([
            "--harness",
            harness,
            "--root",
            &format!("fixtures/tools/{harness}"),
            "--format",
            "json",
            "search",
        ])
        .args(args)
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    serde_json::from_slice(&output).unwrap()
}

fn hit_entries(report: &serde_json::Value) -> Vec<(String, String)> {
    report["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| {
            (
                hit["entry_id"].as_str().unwrap().to_owned(),
                hit["snippet"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn error_blocks_are_searched_only_when_named_and_never_counted_as_not_searched() {
    for (harness, marker) in [("pi", "markerratelimit"), ("claude-code", "markerapierror")] {
        for kinds in [None, Some("all")] {
            let mut args = vec!["--keyword", marker];
            if let Some(kinds) = kinds {
                args.extend(["--kinds", kinds]);
            }
            let report = tools_search(harness, &args);
            assert_eq!(report["total"], 0, "{harness} {kinds:?}");
            assert!(
                report["not_searched"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|count| count["kind"] != "error" && count["count"] == 0),
                "{harness} {kinds:?}: {report}"
            );
        }
        let report = tools_search(harness, &["--keyword", marker, "--kinds", "all,error"]);
        assert_eq!(report["total"], 1, "{harness}");
        assert_eq!(report["hits"][0]["kind"], "error");
    }
}

#[test]
fn a_regex_over_error_lists_the_failed_requests_that_stopped_the_agent() {
    let pi = tools_search("pi", &["--regex", ".", "--kinds", "error"]);
    assert_eq!(pi["searched"], json!(["error"]));
    assert_eq!(pi["not_searched"], json!([]));
    assert_eq!(
        hit_entries(&pi),
        [("p09".into(), "429 rate limit markerratelimit".into())]
    );
    let claude_code = tools_search("claude-code", &["--regex", ".", "--kinds", "error"]);
    assert_eq!(
        hit_entries(&claude_code),
        [(
            "c11".into(),
            "API Error: markerapierror Can't reach the API server".into()
        )]
    );
}

#[test]
fn a_search_of_opt_in_kinds_alone_reports_nothing_as_not_searched() {
    let output = scrubbed_command()
        .args([
            "--root",
            "fixtures/tools/pi",
            "search",
            "--regex",
            ".",
            "--kinds",
            "error",
        ])
        .assert()
        .success()
        .stderr("")
        .get_output()
        .stdout
        .clone();
    assert!(
        String::from_utf8(output)
            .unwrap()
            .ends_with("1 match in error.\nScope: 1 session; harness pi.\n")
    );
    let mixed = tools_search("pi", &["--regex", ".", "--kinds", "user,error"]);
    let kinds: Vec<_> = mixed["not_searched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|count| count["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        [
            "assistant",
            "thinking",
            "tool_call",
            "tool_result",
            "custom_message"
        ]
    );
}
