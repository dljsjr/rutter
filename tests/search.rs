use assert_cmd::Command;
use rutter::{
    block::Kind,
    boolean::BooleanQuery,
    format::Format,
    harness::Harness,
    query::Query,
    scope::{Location, Scope, Source, Target},
    time::TimeRange,
};
use serde_json::{Value, json};

mod common;

use common::{
    assert_runtime_error, assert_usage_error, json_document, scrubbed_command, toon_document,
};

const SESSION_A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const SESSION_B: &str = "bbbbbbbb-0000-4000-8000-000000000002";

const DEFAULT_KINDS: [&str; 2] = ["user", "assistant"];
const ALL_KINDS: [&str; 6] = [
    "user",
    "assistant",
    "thinking",
    "tool_call",
    "tool_result",
    "custom_message",
];
const ZERO_COUNTS: [(&str, usize); 4] = [
    ("thinking", 0),
    ("tool_call", 0),
    ("tool_result", 0),
    ("custom_message", 0),
];

fn fixture_search() -> Command {
    let mut command = scrubbed_command();
    command.args(["--root", "fixtures/sessions", "search"]);
    command
}

fn search(keyword: &str) -> Value {
    search_keyword_with_options(keyword, &[])
}

fn search_with_options(options: &[&str]) -> Value {
    search_keyword_with_options("garden", options)
}

fn search_keyword_with_options(keyword: &str, options: &[&str]) -> Value {
    json_document(fixture_search().args(["--keyword", keyword]).args(options))
}

/// The `scope` object over `sessions` selected files, with `fields` in place
/// of the defaults.
fn scope(harness: &str, sessions: usize, fields: Value) -> Value {
    let mut scope = json!({
        "sessions": sessions,
        "harness": harness,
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

fn pi_scope(sessions: usize, fields: Value) -> Value {
    scope("pi", sessions, fields)
}

fn counts(not_searched: &[(&str, usize)]) -> Value {
    not_searched
        .iter()
        .map(|(kind, count)| json!({"kind": kind, "count": count}))
        .collect()
}

fn hits(document: &Value) -> &Vec<Value> {
    document["hits"].as_array().unwrap()
}

fn entry_ids(document: &Value) -> Vec<&str> {
    hits(document)
        .iter()
        .map(|hit| hit["entry_id"].as_str().unwrap())
        .collect()
}

fn sorted_entry_ids(document: &Value) -> Vec<&str> {
    let mut ids = entry_ids(document);
    ids.sort_unstable();
    ids
}

/// The session and entry id of each hit, in rank order.
fn hit_entries(document: &Value) -> Vec<(&str, &str)> {
    hits(document)
        .iter()
        .map(|hit| {
            (
                hit["session_id"].as_str().unwrap(),
                hit["entry_id"].as_str().unwrap(),
            )
        })
        .collect()
}

fn hit_kinds(document: &Value) -> Vec<&str> {
    hits(document)
        .iter()
        .map(|hit| hit["kind"].as_str().unwrap())
        .collect()
}

/// Requires every hit of a search without a limit, and the counts and scope
/// of the document.
fn assert_summary(
    document: &Value,
    total: usize,
    searched: &[&str],
    not_searched: &[(&str, usize)],
    scope: Value,
) {
    assert_eq!(hits(document).len(), total, "{document}");
    assert_eq!(document["total"], total, "{document}");
    assert_eq!(document["searched"], json!(searched), "{document}");
    assert_eq!(document["not_searched"], counts(not_searched), "{document}");
    assert_eq!(document["scope"], scope, "{document}");
}

fn harbor_report() -> Value {
    let hit = |session_id: &str, entry_id: &str| {
        json!({
            "session_id": session_id,
            "entry_id": entry_id,
            "timestamp": "2026-01-02T09:00:03.000Z",
            "kind": "user",
            "score": 2.08,
            "snippet": "Twin harbor signal."
        })
    };
    json!({
        "schema_version": 1,
        "hits": [hit(SESSION_A, "a13"), hit(SESSION_B, "b3")],
        "total": 3,
        "searched": DEFAULT_KINDS,
        "not_searched": counts(&[
            ("thinking", 1),
            ("tool_call", 1),
            ("tool_result", 1),
            ("custom_message", 1)
        ]),
        "scope": pi_scope(2, json!({}))
    })
}

#[test]
fn json_search_prints_the_exact_versioned_fixture_report() {
    assert_eq!(
        json_document(fixture_search().args(["--keyword", "harbor", "--limit", "2"])),
        harbor_report()
    );
}

#[test]
fn toon_search_decodes_to_the_exact_versioned_fixture_report() {
    assert_eq!(
        toon_document(fixture_search().args(["--keyword", "harbor", "--limit", "2"])),
        harbor_report()
    );
}

#[test]
fn json_search_limits_hits_without_changing_the_total() {
    for limit in [1, 2, 20] {
        let document = search_keyword_with_options("garden", &["--limit", &limit.to_string()]);
        assert_eq!(hits(&document).len(), limit.min(4));
        assert_eq!(document["total"], 4);
        assert_eq!(document["searched"], json!(DEFAULT_KINDS));
        assert_eq!(document["not_searched"], counts(&ZERO_COUNTS));
        assert_eq!(document["scope"], pi_scope(2, json!({})));
    }
}

#[test]
fn json_search_keeps_zero_counts_for_every_unsearched_conversation_kind() {
    let document = search_keyword_with_options("beacon", &["--kinds", "tool_result"]);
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
    assert_summary(
        &search_keyword_with_options("harbor", &["--kinds", "all"]),
        7,
        &ALL_KINDS,
        &[],
        pi_scope(2, json!({})),
    );
}

#[test]
fn json_search_scope_keeps_the_project_and_normalized_time_bounds() {
    let document = search_keyword_with_options(
        "harbor",
        &[
            "--project",
            "/Users/me/proj-b",
            "--since",
            "2026-01-02T10:00:03+01:00",
            "--until",
            "2026-01-02T10:00:07+01:00",
        ],
    );
    assert_eq!(document["total"], 2);
    assert_eq!(
        document["scope"],
        pi_scope(
            1,
            json!({
                "project": "/Users/me/proj-b",
                "since": "2026-01-02T09:00:03.000Z",
                "until": "2026-01-02T09:00:07.000Z"
            })
        )
    );
}

#[test]
fn json_search_scope_names_the_selected_session() {
    let document = search_keyword_with_options("harbor", &["--session", SESSION_A]);
    assert_eq!(document["total"], 1);
    assert_eq!(document["hits"][0]["session_id"], SESSION_A);
    assert_eq!(
        document["scope"],
        pi_scope(1, json!({"session": SESSION_A}))
    );
}

#[test]
fn json_search_scope_reports_when_the_active_session_was_excluded() {
    let document = json_document(
        fixture_search()
            .env("PI_SESSION_ID", SESSION_B)
            .args(["--keyword", "harbor"]),
    );
    assert_eq!(document["total"], 1);
    assert_eq!(
        document["scope"],
        pi_scope(1, json!({"active_excluded": true}))
    );
}

#[test]
fn json_search_with_zero_sessions_keeps_empty_hits_zero_counts_and_scope() {
    let empty_path = tempfile::tempdir().unwrap();
    let document = json_document(fixture_search().env("PATH", empty_path.path()).args([
        "--keyword",
        "harbor",
        "--project",
        "/no-sessions",
    ]));
    assert_eq!(
        document,
        json!({
            "schema_version": 1,
            "hits": [],
            "total": 0,
            "searched": DEFAULT_KINDS,
            "not_searched": counts(&ZERO_COUNTS),
            "scope": pi_scope(0, json!({"project": "/no-sessions"}))
        })
    );
}

#[test]
fn json_search_reports_claude_code_hits_counts_and_harness() {
    let document = json_document(scrubbed_command().args([
        "--harness",
        "claude-code",
        "--root",
        "fixtures/claude-code/projects",
        "search",
        "--keyword",
        "harbor",
    ]));
    assert_eq!(document["total"], 4);
    let mut coordinates = hit_entries(&document);
    assert_eq!(coordinates.len(), 4);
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
        counts(&[
            ("thinking", 2),
            ("tool_call", 1),
            ("tool_result", 2),
            ("custom_message", 1)
        ])
    );
    assert_eq!(document["scope"], scope("claude-code", 2, json!({})));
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
            let command = || {
                let mut command = scrubbed_command();
                command
                    .args([
                        "--harness",
                        harness,
                        "--root",
                        root,
                        "search",
                        "--keyword",
                        "harbor",
                    ])
                    .args(&options);
                command
            };
            assert_eq!(
                toon_document(&mut command()),
                json_document(&mut command()),
                "{harness} {options:?}"
            );
        }
    }
}

#[test]
fn json_search_errors_stay_plain_text_on_stderr_without_stdout() {
    let stderr = assert_runtime_error(fixture_search().args([
        "--format",
        "json",
        "--keyword",
        "harbor",
        "--session",
        "missing-id",
    ]));
    assert!(serde_json::from_slice::<Value>(&stderr).is_err());
}

fn is_rounded_to_two_decimals(score: f64) -> bool {
    (score * 100.0).round() / 100.0 == score
}

#[test]
fn json_search_hits_keep_rounded_scores() {
    for keyword in ["harbor", "garden", "lighthouse", "fullwidth"] {
        let document = search(keyword);
        assert!(!hits(&document).is_empty(), "{keyword}");
        for hit in hits(&document) {
            let score = hit["score"].as_f64().unwrap();
            assert!(is_rounded_to_two_decimals(score), "{keyword}: {hit}");
        }
    }
}

#[test]
fn default_beacon_reports_matches_in_unsearched_kinds() {
    assert_summary(
        &search("beacon"),
        0,
        &DEFAULT_KINDS,
        &[
            ("thinking", 0),
            ("tool_call", 1),
            ("tool_result", 2),
            ("custom_message", 0),
        ],
        pi_scope(2, json!({})),
    );
}

#[test]
fn default_harbor_reports_three_hits_and_unsearched_counts() {
    assert_summary(
        &search("harbor"),
        3,
        &DEFAULT_KINDS,
        &[
            ("thinking", 1),
            ("tool_call", 1),
            ("tool_result", 1),
            ("custom_message", 1),
        ],
        pi_scope(2, json!({})),
    );
}

#[test]
fn included_tool_results_report_beacon_hits_and_other_counts() {
    let document = search_keyword_with_options("beacon", &["--kinds", "tool_result"]);
    assert_eq!(hit_kinds(&document), ["tool_result", "tool_result"]);
    assert_summary(
        &document,
        2,
        &["tool_result"],
        &[
            ("user", 0),
            ("assistant", 0),
            ("thinking", 0),
            ("tool_call", 1),
            ("custom_message", 0),
        ],
        pi_scope(2, json!({})),
    );
}

#[test]
fn all_except_tools_harbor_reports_five_hits_and_tool_counts() {
    assert_summary(
        &search_keyword_with_options(
            "harbor",
            &["--kinds", "all", "--exclude", "tool_call,tool_result"],
        ),
        5,
        &["user", "assistant", "thinking", "custom_message"],
        &[("tool_call", 1), ("tool_result", 1)],
        pi_scope(2, json!({})),
    );
}

#[test]
fn one_excluded_kind_is_reported_on_its_own() {
    assert_summary(
        &search_keyword_with_options("harbor", &["--kinds", "all", "--exclude", "thinking"]),
        6,
        &[
            "user",
            "assistant",
            "tool_call",
            "tool_result",
            "custom_message",
        ],
        &[("thinking", 1)],
        pi_scope(2, json!({})),
    );
}

#[test]
fn unsearched_count_requires_every_term_in_one_block() {
    assert_summary(
        &search("harbor beacon"),
        0,
        &DEFAULT_KINDS,
        &[
            ("thinking", 0),
            ("tool_call", 1),
            ("tool_result", 1),
            ("custom_message", 0),
        ],
        pi_scope(2, json!({})),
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
        let document = search_keyword_with_options(marker, &["--kinds", kind]);
        assert_eq!(hit_kinds(&document), [kind], "{document}");
        assert_eq!(document["total"], 1, "{document}");
    }
}

#[test]
fn tool_call_snippet_shows_name_and_json_arguments() {
    let document = search_keyword_with_options("markertoolcall", &["--kinds", "tool_call"]);
    assert_eq!(
        document["hits"][0]["snippet"],
        "read {\"path\":\"markertoolcall\"}"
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
        assert_summary(
            &search_keyword_with_options(marker, &["--kinds", "all"]),
            0,
            &ALL_KINDS,
            &[],
            pi_scope(2, json!({})),
        );
    }
}

#[test]
fn custom_marker_only_matches_conversation_custom_message() {
    let document = search_keyword_with_options("markercustom", &["--kinds", "all"]);
    assert_eq!(hit_entries(&document), [(SESSION_A, "a9")]);
    assert_eq!(hit_kinds(&document), ["custom_message"]);
    assert_summary(&document, 1, &ALL_KINDS, &[], pi_scope(2, json!({})));
}

#[test]
fn unsearched_counts_normalize_block_text_with_nfkc_and_lowercase() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("project");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("session.jsonl"), "{\"type\":\"message\",\"id\":\"a\",\"timestamp\":\"2026-01-01T00:00:00Z\",\"message\":{\"role\":\"toolResult\",\"content\":\"ＨＡＲＢＯＲ\"}}\n").unwrap();
    let document = json_document(scrubbed_command().arg("--root").arg(root.path()).args([
        "search",
        "--keyword",
        "harbor",
    ]));
    assert_summary(
        &document,
        0,
        &DEFAULT_KINDS,
        &[
            ("thinking", 0),
            ("tool_call", 0),
            ("tool_result", 1),
            ("custom_message", 0),
        ],
        pi_scope(1, json!({})),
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
        json_document(scrubbed_command().arg("--root").arg(root.path()).args([
            "search",
            "--keyword",
            "harbor",
        ]))
    };
    std::fs::write(&file, user).unwrap();
    let before = run();
    std::fs::write(&file, format!("{user}{tool}")).unwrap();
    let after = run();
    assert_eq!(before["hits"], after["hits"]);
    assert_eq!(
        after["not_searched"],
        counts(&[
            ("thinking", 0),
            ("tool_call", 0),
            ("tool_result", 1),
            ("custom_message", 0)
        ])
    );
    assert_eq!(after["scope"], pi_scope(1, json!({})));
}

#[test]
fn every_query_term_must_match_the_same_block() {
    let document = search("shared garden");
    assert_eq!(entry_ids(&document), ["a2"]);
    assert_summary(
        &document,
        1,
        &DEFAULT_KINDS,
        &ZERO_COUNTS,
        pi_scope(2, json!({})),
    );
}

#[test]
fn repeated_terms_produce_the_same_output() {
    assert_eq!(search("garden garden"), search("garden"));
}

#[test]
fn equal_score_and_timestamp_hits_are_ordered_by_session_id() {
    assert_eq!(
        hit_entries(&search("twin harbor")),
        [(SESSION_A, "a13"), (SESSION_B, "b3")]
    );
}

#[test]
fn equal_score_hits_in_one_session_are_newest_first() {
    assert_eq!(entry_ids(&search("echo valley")), ["a15", "a14"]);
}

#[test]
fn orchard_matches_lowercase_and_uppercase_blocks() {
    assert_eq!(sorted_entry_ids(&search("orchard")), ["a5", "b1"]);
}

#[test]
fn fullwidth_queries_match_and_snippet_starts_at_original_text() {
    for keyword in ["fullwidth", "ＦＵＬＬＷＩＤＴＨ"] {
        let document = search(keyword);
        assert_eq!(entry_ids(&document), ["a5"], "{keyword}");
        assert_eq!(
            document["hits"][0]["snippet"],
            "Shared orchard ＦＵＬＬＷＩＤＴＨ."
        );
    }
}

#[test]
fn unicode_case_variants_find_ecole() {
    for keyword in ["école", "ÉCOLE"] {
        assert_eq!(entry_ids(&search(keyword)), ["b6"], "{keyword}");
    }
}

#[test]
fn long_lighthouse_snippet_has_ellipses_at_both_ends() {
    let document = search("lighthouse");
    assert_eq!(entry_ids(&document), ["b5"]);
    assert_eq!(
        document["hits"][0]["snippet"],
        "…ge wakes slowly as boats leave the sheltered harbor. At the lighthouse a brass bell hangs beside the door, and a narrow stair winds upward through the old stone…"
    );
}

#[test]
fn excluded_marker_words_produce_no_matches() {
    for (marker, [thinking, tool_call, tool_result, custom_message]) in [
        ("markertoolresult", [0, 0, 1, 0]),
        ("markerthinking", [1, 0, 0, 0]),
        ("markertoolcall", [0, 1, 0, 0]),
        ("markercustommessage", [0, 0, 0, 1]),
        ("markersystem", [0, 0, 0, 0]),
        ("markerbash", [0, 0, 0, 0]),
        ("markercustom", [0, 0, 0, 1]),
        ("markercompaction", [0, 0, 0, 0]),
        ("markerbranchsummary", [0, 0, 0, 0]),
        ("markersubagent", [0, 0, 0, 0]),
        ("markeroldsubagent", [0, 0, 0, 0]),
    ] {
        assert_summary(
            &search(marker),
            0,
            &DEFAULT_KINDS,
            &[
                ("thinking", thinking),
                ("tool_call", tool_call),
                ("tool_result", tool_result),
                ("custom_message", custom_message),
            ],
            pi_scope(2, json!({})),
        );
    }
}

#[test]
fn first_hit_has_exact_fields_and_a_two_decimal_score() {
    let document = search("shared garden");
    let hit = &document["hits"][0];
    assert_eq!(hit["timestamp"], "2026-01-01T09:00:02.000Z");
    assert_eq!(hit["kind"], "user");
    assert_eq!(hit["session_id"], SESSION_A);
    assert_eq!(hit["entry_id"], "a2");
    assert!(is_rounded_to_two_decimals(hit["score"].as_f64().unwrap()));
}

#[test]
fn empty_root_exits_one_without_stdout() {
    let root = tempfile::tempdir().unwrap();
    assert_runtime_error(scrubbed_command().arg("--root").arg(root.path()).args([
        "search",
        "--keyword",
        "garden",
    ]));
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
    let document = json_document(scrubbed_command().arg("--root").arg(root.path()).args([
        "search",
        "--keyword",
        "same",
    ]));
    assert_eq!(hit_entries(&document), [("plain", "a"), ("plain", "z")]);
}

#[test]
fn tied_hits_in_one_entry_show_the_snippet_of_each_block_in_block_order() {
    let directory = tempfile::tempdir().unwrap();
    let line = json!({
        "type":"message", "id":"entry", "timestamp":"2026-01-01T00:00:00.000Z",
        "message":{"role":"user", "content":[
            {"type":"text", "text":"same orchard A"},
            {"type":"text", "text":"same orchard B"}
        ]}
    });
    std::fs::write(directory.path().join("s.jsonl"), line.to_string()).unwrap();
    let report = json_document(
        scrubbed_command()
            .arg("--session-dir")
            .arg(directory.path())
            .args(["search", "--keyword", "orchard"]),
    );
    assert_eq!(report["total"], 2);
    assert_eq!(report["hits"][0]["snippet"], "same orchard A");
    assert_eq!(report["hits"][1]["snippet"], "same orchard B");
}

#[test]
fn garden_hits_are_ordered_by_score_then_newest_timestamp() {
    let document = search("garden");
    assert_eq!(entry_ids(&document), ["a4", "a2", "a3", "a1"]);
    assert_summary(
        &document,
        4,
        &DEFAULT_KINDS,
        &ZERO_COUNTS,
        pi_scope(2, json!({})),
    );
}

#[test]
fn search_filters_blocks_before_ranking() {
    let document = fixture_query(
        Query::Keyword(rutter::rank::terms("garden").unwrap()),
        &[Kind::User],
        20,
        Target::All,
        &TimeRange::default(),
    );
    assert_eq!(hit_kinds(&document), ["user", "user"]);
}

fn fixture_query(
    query: Query,
    searched: &[Kind],
    limit: usize,
    target: Target,
    range: &TimeRange,
) -> Value {
    let source = Source {
        harness: Harness::Pi,
        location: Location::Root("fixtures/sessions".into()),
    };
    let scope = Scope {
        nested: false,
        target,
        exclude_projects: vec![],
        active: vec![],
        active_file: None,
    };
    let output = rutter::search::search(
        &source,
        &query,
        searched,
        limit,
        &scope,
        range,
        Format::Json,
    )
    .unwrap();
    serde_json::from_str(&output).unwrap()
}

fn boolean_fixture(expression: &str) -> Value {
    fixture_query(
        Query::Boolean(BooleanQuery::parse(expression).unwrap()),
        &[Kind::User, Kind::Assistant],
        20,
        Target::All,
        &TimeRange::default(),
    )
}

#[test]
fn a_boolean_conjunction_reports_the_same_hits_and_statistics_as_keyword() {
    let report = boolean_fixture("twin AND harbor");
    assert_eq!(
        hit_entries(&report),
        [(SESSION_A, "a13"), (SESSION_B, "b3")]
    );
    assert_eq!(report, search("twin harbor"));
}

#[test]
fn boolean_demo_matches_either_branch_and_excludes_the_negated_phrase() {
    let report = boolean_fixture(r#"(garden OR "quiet path") AND NOT "garden lantern""#);
    assert_summary(
        &report,
        4,
        &DEFAULT_KINDS,
        &ZERO_COUNTS,
        pi_scope(2, json!({})),
    );
    let mut coordinates = hit_entries(&report);
    coordinates.sort_unstable();
    assert_eq!(
        coordinates,
        [
            (SESSION_A, "a1"),
            (SESSION_A, "a2"),
            (SESSION_A, "a4"),
            (SESSION_B, "b5")
        ]
    );
}

fn hit_at<'a>(report: &'a Value, entry_id: &str) -> &'a Value {
    hits(report)
        .iter()
        .find(|hit| hit["entry_id"] == entry_id)
        .unwrap()
}

#[test]
fn a_positive_atom_scores_even_when_its_branch_does_not_qualify() {
    let report = boolean_fixture("harbor OR (lighthouse AND missing)");
    assert_eq!(
        hit_at(&report, "b5")["score"],
        hit_at(&search("harbor lighthouse"), "b5")["score"]
    );
}

#[test]
fn an_atom_present_only_under_negation_does_not_score() {
    let report = boolean_fixture("lighthouse OR NOT quiet");
    assert_eq!(
        hit_at(&report, "b5")["score"],
        hit_at(&search("lighthouse"), "b5")["score"]
    );
}

#[test]
fn an_earlier_negated_atom_does_not_anchor_a_boolean_snippet() {
    let report = boolean_fixture("lighthouse OR NOT quiet");
    assert_eq!(
        hit_at(&report, "b5")["snippet"],
        hit_at(&search("lighthouse"), "b5")["snippet"]
    );
}

#[test]
fn a_negative_only_query_scores_zero_and_uses_the_existing_ties_and_snippet_start() {
    let report =
        boolean_fixture(r#"NOT (orchard OR "garden lantern" OR (lighthouse AND missing))"#);
    assert_eq!(report["total"], 12);
    assert_eq!(
        hit_entries(&report),
        [
            (SESSION_A, "a15"),
            (SESSION_A, "a14"),
            (SESSION_B, "b6"),
            (SESSION_B, "b5"),
            (SESSION_A, "a13"),
            (SESSION_B, "b3"),
            (SESSION_B, "b2"),
            (SESSION_A, "a4"),
            (SESSION_A, "a4"),
            (SESSION_A, "a2"),
            (SESSION_A, "a1"),
            (SESSION_A, "a1"),
        ]
    );
    assert!(hits(&report).iter().all(|hit| hit["score"] == 0.0));
    assert!(
        report["hits"][3]["snippet"]
            .as_str()
            .unwrap()
            .starts_with("A quiet path follows the coast above the water.")
    );
    assert_eq!(report["hits"][7]["snippet"], "Silver river stones.");
    assert_eq!(report["hits"][8]["snippet"], "Golden garden leaves.");
}

#[test]
fn a_boolean_phrase_is_normalized_and_cannot_join_adjacent_blocks() {
    let report = boolean_fixture(r#""plans grow. shared" OR "ＯＲＣＨＡＲＤ ＦＵＬＬＷＩＤＴＨ.""#);
    assert_eq!(hit_entries(&report), [(SESSION_A, "a5")]);
    assert_eq!(report["total"], 1);
}

#[test]
fn double_negation_scores_each_repeated_normalized_atom_once() {
    let report =
        boolean_fixture("NOT (harbor AND missing) AND (NOT NOT ＨＡＲＢＯＲ OR NOT NOT Harbor)");
    assert_eq!(report, search("harbor"));
}

#[test]
fn boolean_counts_use_the_whole_expression_inside_the_requested_scope() {
    let since = "2026-01-02T09:00:03Z";
    let until = "2026-01-02T09:00:12Z";
    let utc = &jiff::tz::TimeZone::UTC;
    let report = fixture_query(
        Query::Boolean(
            BooleanQuery::parse(r#"(harbor OR beacon) AND NOT "harbor beacon""#).unwrap(),
        ),
        &[Kind::User, Kind::Assistant],
        1,
        Target::Session(SESSION_B.into()),
        &TimeRange {
            since: Some(rutter::time::since(since, utc).unwrap()),
            until: Some(rutter::time::until(until, utc).unwrap()),
        },
    );
    assert_eq!(report["total"], 2);
    assert_eq!(hit_entries(&report), [(SESSION_B, "b3")]);
    assert_eq!(report["hits"][0]["timestamp"], "2026-01-02T09:00:03.000Z");
    assert_eq!(hit_kinds(&report), ["user"]);
    assert_eq!(report["searched"], json!(DEFAULT_KINDS));
    assert_eq!(
        report["not_searched"],
        counts(&[
            ("thinking", 0),
            ("tool_call", 0),
            ("tool_result", 1),
            ("custom_message", 1),
        ])
    );
    assert_eq!(
        report["scope"],
        pi_scope(
            1,
            json!({
                "session": SESSION_B,
                "since": "2026-01-02T09:00:03.000Z",
                "until": "2026-01-02T09:00:12.000Z",
            })
        )
    );
}

#[test]
fn a_matching_phrase_contributes_as_one_scoring_term() {
    let report = boolean_fixture(r#""quiet path""#);
    assert_eq!(hit_entries(&report), [(SESSION_B, "b5")]);
    assert_eq!(
        report["hits"][0]["score"],
        search("lighthouse")["hits"][0]["score"]
    );
}

fn semantic_fixture(
    score: &(dyn Fn(&str) -> f64 + Sync),
    searched: &[rutter::block::Kind],
    limit: usize,
    target: rutter::scope::Target,
    range: &rutter::time::TimeRange,
    format: rutter::format::Format,
) -> String {
    let source = rutter::scope::Source {
        harness: rutter::harness::Harness::Pi,
        location: rutter::scope::Location::Root("fixtures/sessions".into()),
    };
    let scope = rutter::scope::Scope {
        nested: false,
        target,
        exclude_projects: vec![],
        active: vec![],
        active_file: None,
    };
    rutter::search::search_semantic(&source, score, searched, limit, &scope, range, format).unwrap()
}

#[test]
fn semantic_search_keeps_the_top_scored_block_and_counts_all_candidates() {
    use rutter::block::Kind;
    let output = semantic_fixture(
        &|text| match text {
            "Golden garden leaves." => 1.0,
            "Bright garden lantern." => 0.6,
            _ => 0.0,
        },
        &[Kind::User, Kind::Assistant],
        1,
        rutter::scope::Target::All,
        &rutter::time::TimeRange::default(),
        rutter::format::Format::Json,
    );
    let document: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(hit_entries(&document), [(SESSION_A, "a4")]);
    assert_eq!(document["hits"][0]["snippet"], "Golden garden leaves.");
    assert_eq!(document["hits"][0]["score"], 1.0);
    assert_eq!(document["total"], 15);
    assert_eq!(document["not_searched"], json!([]));
}

#[test]
fn semantic_search_scores_only_blocks_in_the_requested_scope_and_kinds() {
    use rutter::{block::Kind, scope::Target, time};
    let range = time::TimeRange {
        since: Some(time::since("2026-01-02T09:00:07Z", &jiff::tz::TimeZone::UTC).unwrap()),
        until: Some(time::until("2026-01-02T09:00:08Z", &jiff::tz::TimeZone::UTC).unwrap()),
    };
    let output = semantic_fixture(
        &|text| {
            assert_eq!(text, "harbor beacon result.");
            0.5
        },
        &[Kind::ToolResult],
        2,
        Target::Session(SESSION_B.into()),
        &range,
        rutter::format::Format::Json,
    );
    let document: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(hit_entries(&document), [(SESSION_B, "b7")]);
    assert_eq!(document["searched"], json!(["tool_result"]));
    assert_eq!(document["scope"]["session"], SESSION_B);
    assert_eq!(document["scope"]["sessions"], 1);
    assert_eq!(document["total"], 1);
}

#[test]
fn semantic_text_distinguishes_scored_candidates_from_exact_matches() {
    use rutter::{block::Kind, format::Format, scope::Target, time::TimeRange};
    let output = semantic_fixture(
        &|text| {
            if text == "Golden garden leaves." {
                1.0
            } else {
                0.0
            }
        },
        &[Kind::User, Kind::Assistant],
        1,
        Target::All,
        &TimeRange::default(),
        Format::Text,
    );
    insta::assert_snapshot!(output, @r"
    1. 2026-01-01T09:00:04.000Z  assistant  session aaaaaaaa-0000-4000-8000-000000000001  entry a4  score 1.00
        Golden garden leaves.

    Showing 1 of 15 scored candidates in user, assistant.
    Scope: 2 sessions; harness pi.
    ");
}

#[test]
fn include_user_prints_only_user_garden_hits() {
    let document = search_with_options(&["--kinds", "user"]);
    assert_eq!(sorted_entry_ids(&document), ["a1", "a2"]);
    assert_eq!(hit_kinds(&document), ["user", "user"]);
    assert_summary(
        &document,
        2,
        &["user"],
        &[
            ("assistant", 2),
            ("thinking", 0),
            ("tool_call", 0),
            ("tool_result", 0),
            ("custom_message", 0),
        ],
        pi_scope(2, json!({})),
    );
}

#[test]
fn exclude_user_prints_only_assistant_garden_hits() {
    let document = search_with_options(&["--exclude", "user"]);
    assert_eq!(sorted_entry_ids(&document), ["a3", "a4"]);
    assert_eq!(hit_kinds(&document), ["assistant", "assistant"]);
    assert_summary(
        &document,
        2,
        &["assistant"],
        &[
            ("user", 2),
            ("thinking", 0),
            ("tool_call", 0),
            ("tool_result", 0),
            ("custom_message", 0),
        ],
        pi_scope(2, json!({})),
    );
}

#[test]
fn include_all_keeps_default_hits_and_names_all_kinds() {
    let document = search_with_options(&["--kinds", "all"]);
    let hits: Vec<_> = hits(&document)
        .iter()
        .map(|hit| {
            (
                hit["kind"].as_str().unwrap(),
                hit["session_id"].as_str().unwrap(),
                hit["entry_id"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        hits,
        [
            ("assistant", SESSION_A, "a4"),
            ("user", SESSION_A, "a2"),
            ("assistant", SESSION_A, "a3"),
            ("user", SESSION_A, "a1"),
        ]
    );
    assert_summary(&document, 4, &ALL_KINDS, &[], pi_scope(2, json!({})));
}

#[test]
fn include_thinking_has_no_matches_yet() {
    assert_summary(
        &search_with_options(&["--kinds", "thinking"]),
        0,
        &["thinking"],
        &[
            ("user", 2),
            ("assistant", 2),
            ("tool_call", 0),
            ("tool_result", 0),
            ("custom_message", 0),
        ],
        pi_scope(2, json!({})),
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
        let score = |document: &Value| {
            hits(document)
                .iter()
                .find(|hit| hit["entry_id"] == entry)
                .unwrap()["score"]
                .as_f64()
                .unwrap()
        };
        assert_ne!(score(&default), score(&user), "{entry}");
    }
}

#[test]
fn invalid_selections_are_usage_errors_in_search() {
    for options in [
        vec!["--kinds", "user", "--exclude", "user"],
        vec!["--kinds", "nonsense"],
        vec!["--exclude", "all"],
    ] {
        assert_usage_error(fixture_search().args(["--keyword", "garden"]).args(options));
    }
}

#[test]
fn project_option_selects_its_sessions_and_states_the_absolute_path() {
    let document = search_keyword_with_options("harbor", &["--project", "/Users/me/proj-b"]);
    assert_eq!(document["total"], 2);
    assert!(
        hit_entries(&document)
            .iter()
            .all(|(session, _)| *session == SESSION_B),
        "{document}"
    );
    assert_eq!(
        document["scope"],
        pi_scope(1, json!({"project": "/Users/me/proj-b"}))
    );
}

#[test]
fn include_active_searches_the_active_session_without_an_exclusion_clause() {
    let document = json_document(fixture_search().env("PI_SESSION_ID", SESSION_B).args([
        "--keyword",
        "harbor",
        "--include-active",
    ]));
    assert_eq!(document["total"], 3);
    assert_eq!(document["scope"], pi_scope(2, json!({})));
}

#[test]
fn naming_the_active_session_searches_it_without_an_exclusion_clause() {
    let document = json_document(fixture_search().env("PI_SESSION_ID", SESSION_A).args([
        "--keyword",
        "harbor",
        "--session",
        SESSION_A,
    ]));
    assert_eq!(document["total"], 1);
    assert_eq!(
        document["scope"],
        pi_scope(1, json!({"session": SESSION_A}))
    );
}

#[test]
fn missing_session_is_a_runtime_error_without_stdout() {
    assert_runtime_error(fixture_search().args(["--keyword", "harbor", "--session", "missing-id"]));
}

#[test]
fn relative_project_uses_the_binary_working_directory() {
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
    let document = json_document(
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
            ]),
    );
    assert_eq!(document["total"], 1);
    assert_eq!(
        document["scope"],
        pi_scope(1, json!({"project": project.to_str().unwrap()}))
    );
}

#[test]
fn since_option_filters_entries_and_states_the_utc_bound() {
    let document = search_keyword_with_options("harbor", &["--since", "2026-01-02T09:00:04Z"]);
    assert_eq!(entry_ids(&document), ["b5"]);
    assert_eq!(document["total"], 1);
    assert_eq!(
        document["scope"],
        pi_scope(2, json!({"since": "2026-01-02T09:00:04.000Z"}))
    );
}

#[test]
fn until_date_uses_the_system_zone_and_the_next_local_midnight() {
    let document = json_document(fixture_search().env("TZ", "America/Chicago").args([
        "--keyword",
        "garden",
        "--until",
        "2026-01-01",
    ]));
    assert_eq!(document["total"], 4);
    assert_eq!(
        document["scope"],
        pi_scope(2, json!({"until": "2026-01-02T06:00:00.000Z"}))
    );
}

#[test]
fn both_time_bounds_limit_hits_and_unsearched_counts() {
    let document = search_keyword_with_options(
        "harbor",
        &[
            "--since",
            "2026-01-02T09:00:03Z",
            "--until",
            "2026-01-02T09:00:07Z",
        ],
    );
    assert_eq!(sorted_entry_ids(&document), ["a13", "b3", "b5"]);
    assert_summary(
        &document,
        3,
        &DEFAULT_KINDS,
        &ZERO_COUNTS,
        pi_scope(
            2,
            json!({"since": "2026-01-02T09:00:03.000Z", "until": "2026-01-02T09:00:07.000Z"}),
        ),
    );
}

#[test]
fn same_local_date_bounds_cover_exactly_that_day() {
    let document = json_document(fixture_search().env("TZ", "America/Chicago").args([
        "--keyword",
        "garden",
        "--since",
        "2026-01-01",
        "--until",
        "2026-01-01",
    ]));
    assert_eq!(document["total"], 4);
    assert_eq!(
        document["scope"],
        pi_scope(
            2,
            json!({"since": "2026-01-01T06:00:00.000Z", "until": "2026-01-02T06:00:00.000Z"})
        )
    );
}

#[test]
fn reversed_time_bounds_succeed_without_matches_but_keep_the_session_count() {
    assert_summary(
        &search_keyword_with_options(
            "harbor",
            &[
                "--since",
                "2026-01-03T00:00:00Z",
                "--until",
                "2026-01-01T00:00:00Z",
            ],
        ),
        0,
        &DEFAULT_KINDS,
        &ZERO_COUNTS,
        pi_scope(
            2,
            json!({"since": "2026-01-03T00:00:00.000Z", "until": "2026-01-01T00:00:00.000Z"}),
        ),
    );
}

#[test]
fn project_time_and_active_scope_clauses_are_reported_together() {
    let empty_path = tempfile::tempdir().unwrap();
    let document = json_document(
        fixture_search()
            .env("PI_SESSION_ID", SESSION_B)
            .env("PATH", empty_path.path())
            .args([
                "--keyword",
                "harbor",
                "--project",
                "/Users/me/proj-b",
                "--since",
                "2026-01-02T00:00:00Z",
                "--until",
                "2026-01-03T00:00:00Z",
            ]),
    );
    assert_summary(
        &document,
        0,
        &DEFAULT_KINDS,
        &ZERO_COUNTS,
        pi_scope(
            0,
            json!({
                "project": "/Users/me/proj-b",
                "since": "2026-01-02T00:00:00.000Z",
                "until": "2026-01-03T00:00:00.000Z",
                "active_excluded": true
            }),
        ),
    );
}

fn tools_search(harness: &str, args: &[&str]) -> Value {
    json_document(
        scrubbed_command()
            .args([
                "--harness",
                harness,
                "--root",
                &format!("fixtures/tools/{harness}"),
                "search",
            ])
            .args(args),
    )
}

fn hit_snippets(report: &Value) -> Vec<(String, String)> {
    hits(report)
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
        hit_snippets(&pi),
        [("p09".into(), "429 rate limit markerratelimit".into())]
    );
    let claude_code = tools_search("claude-code", &["--regex", ".", "--kinds", "error"]);
    assert_eq!(
        hit_snippets(&claude_code),
        [(
            "c11".into(),
            "API Error: markerapierror Can't reach the API server".into()
        )]
    );
}

#[test]
fn a_search_of_opt_in_kinds_alone_reports_nothing_as_not_searched() {
    assert_summary(
        &tools_search("pi", &["--regex", ".", "--kinds", "error"]),
        1,
        &["error"],
        &[],
        pi_scope(1, json!({})),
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
