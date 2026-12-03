use assert_cmd::Command;
use serde_json::{Value, json};

mod common;

use common::{json_document, scrubbed_command};

const ROOT: &str = "fixtures/claude-code/projects";
const SESSION_A: &str = "11111111-0000-4000-8000-000000000001";
const SESSION_B: &str = "22222222-0000-4000-8000-000000000002";

const DEFAULT_KINDS: [&str; 2] = ["user", "assistant"];
const ALL_KINDS: [&str; 6] = [
    "user",
    "assistant",
    "thinking",
    "tool_call",
    "tool_result",
    "custom_message",
];

fn command() -> Command {
    let mut command = scrubbed_command();
    command.args(["--harness", "claude-code", "--root", ROOT]);
    command
}

fn run(args: &[&str]) -> Value {
    json_document(command().args(args))
}

fn bare() -> Command {
    let mut command = scrubbed_command();
    command.args(["--harness", "claude-code"]);
    command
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

fn claude_code_scope(sessions: usize, fields: Value) -> Value {
    scope("claude-code", sessions, fields)
}

fn hits(document: &Value) -> &Vec<Value> {
    document["hits"].as_array().unwrap()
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
    let not_searched: Vec<_> = not_searched
        .iter()
        .map(|(kind, count)| json!({"kind": kind, "count": count}))
        .collect();
    assert_eq!(document["not_searched"], json!(not_searched), "{document}");
    assert_eq!(document["scope"], scope, "{document}");
}

fn entry(id: &str, timestamp: &str, blocks: Value) -> Value {
    json!({"id": id, "timestamp": timestamp, "boundary": null, "blocks": blocks})
}

fn compaction(id: &str, timestamp: &str) -> Value {
    json!({
        "id": id,
        "timestamp": timestamp,
        "boundary": {"kind": "compaction", "entry_id": null},
        "blocks": []
    })
}

fn a03() -> Value {
    entry(
        "a03",
        "2026-01-01T09:00:03.000Z",
        json!([
            {"kind": "thinking", "text": "Consider harbor routes."},
            {"kind": "tool_call", "text": "Read {\"path\":\"harbor map\"}"},
            {"kind": "tool_call", "text": "Grep {\"pattern\":\"garden\"}"}
        ]),
    )
}

fn a07() -> Value {
    entry(
        "a07",
        "2026-01-01T09:00:07.000Z",
        json!([
            {"kind": "tool_result", "text": "Harbor map result."},
            {"kind": "tool_result", "text": "Garden grep result."},
            {"kind": "tool_result", "text": "Second garden line."}
        ]),
    )
}

fn a09() -> Value {
    entry(
        "a09",
        "2026-01-01T09:00:09.000Z",
        json!([
            {"kind": "thinking", "text": "Quiet harbor thought."},
            {"kind": "assistant", "text": "Garden answer."},
            {"kind": "tool_call", "text": "Bash {\"command\":\"ls\"}"}
        ]),
    )
}

fn a14() -> Value {
    entry(
        "a14",
        "2026-01-01T09:00:14.000Z",
        json!([{"kind": "custom_message", "text": "markerqueuedmeta"}]),
    )
}

fn a19() -> Value {
    entry(
        "a19",
        "2026-01-01T09:00:19.000Z",
        json!([{"kind": "user", "text": "Garden after compaction."}]),
    )
}

fn show_window(anchor: &str, before: &str, after: &str) -> Value {
    let document = run(&[
        "show", SESSION_A, "--around", anchor, "--before", before, "--after", after,
    ]);
    assert_eq!(document["session_id"], SESSION_A);
    assert_eq!(document["anchor_id"], anchor);
    document
}

#[test]
fn default_search_finds_four_harbor_hits_and_counts_the_unsearched_kinds() {
    assert_summary(
        &run(&["search", "--keyword", "harbor"]),
        4,
        &DEFAULT_KINDS,
        &[
            ("thinking", 2),
            ("tool_call", 1),
            ("tool_result", 2),
            ("custom_message", 1),
        ],
        claude_code_scope(2, json!({})),
    );
}

#[test]
fn include_all_finds_ten_harbor_hits_and_has_no_unsearched_line() {
    assert_summary(
        &run(&["search", "--keyword", "harbor", "--kinds", "all"]),
        10,
        &ALL_KINDS,
        &[],
        claude_code_scope(2, json!({})),
    );
}

#[test]
fn default_search_for_garden_finds_seven_hits() {
    assert_summary(
        &run(&["search", "--keyword", "garden"]),
        7,
        &DEFAULT_KINDS,
        &[
            ("thinking", 1),
            ("tool_call", 2),
            ("tool_result", 2),
            ("custom_message", 1),
        ],
        claude_code_scope(2, json!({})),
    );
}

#[test]
fn one_included_kind_replaces_the_default_kinds() {
    let document = run(&["search", "--keyword", "harbor", "--kinds", "tool_result"]);
    assert!(
        hits(&document)
            .iter()
            .all(|hit| hit["kind"] == "tool_result"),
        "{document}"
    );
    assert_summary(
        &document,
        2,
        &["tool_result"],
        &[
            ("user", 3),
            ("assistant", 1),
            ("thinking", 2),
            ("tool_call", 1),
            ("custom_message", 1),
        ],
        claude_code_scope(2, json!({})),
    );
}

#[test]
fn hit_line_shows_the_claude_code_session_id_and_entry_id() {
    let document = run(&["search", "--keyword", "lantern"]);
    assert_eq!(hit_entries(&document), [(SESSION_A, "a02")]);
    assert_eq!(document["hits"][0]["kind"], "assistant");
    assert_eq!(document["hits"][0]["snippet"], "Bright garden lantern.");
}

#[test]
fn a_search_hit_on_a_later_result_names_the_entry_that_show_accepts() {
    let document = run(&["search", "--keyword", "grep", "--kinds", "tool_result"]);
    assert_eq!(hit_entries(&document), [(SESSION_A, "a07")]);
    assert_eq!(show_window("a07", "0", "0")["entries"], json!([a07()]));
}

#[test]
fn text_that_is_not_conversation_is_never_found() {
    for marker in [
        "markerblob",
        "markersubagent",
        "markersummary",
        "markersystem",
        "markersystemtwo",
        "markerattachment",
        "markerqueuedlist",
    ] {
        assert_summary(
            &run(&["search", "--keyword", marker, "--kinds", "all"]),
            0,
            &ALL_KINDS,
            &[],
            claude_code_scope(2, json!({})),
        );
        assert_summary(
            &run(&["search", "--keyword", marker]),
            0,
            &DEFAULT_KINDS,
            &[
                ("thinking", 0),
                ("tool_call", 0),
                ("tool_result", 0),
                ("custom_message", 0),
            ],
            claude_code_scope(2, json!({})),
        );
    }
}

#[test]
fn queued_commands_that_are_not_user_prompts_are_custom_messages() {
    for (marker, entry) in [("markerqueuedother", "a13"), ("markerqueuedmeta", "a14")] {
        let document = run(&["search", "--keyword", marker, "--kinds", "custom_message"]);
        assert_eq!(hit_entries(&document), [(SESSION_A, entry)], "{marker}");
        assert_eq!(document["hits"][0]["kind"], "custom_message");
    }
}

#[test]
fn project_a_selects_the_folder_with_every_non_alphanumeric_character_dashed() {
    assert_summary(
        &run(&[
            "search",
            "--keyword",
            "harbor",
            "--project",
            "/Users/me/proj-a",
        ]),
        3,
        &DEFAULT_KINDS,
        &[
            ("thinking", 2),
            ("tool_call", 1),
            ("tool_result", 1),
            ("custom_message", 1),
        ],
        claude_code_scope(1, json!({"project": "/Users/me/proj-a"})),
    );
}

const HARBOR_B_ONLY: [(&str, usize); 4] = [
    ("thinking", 0),
    ("tool_call", 0),
    ("tool_result", 1),
    ("custom_message", 0),
];

#[test]
fn project_b_selects_the_other_folder() {
    let document = run(&[
        "search",
        "--keyword",
        "harbor",
        "--project",
        "/Users/me/proj-b",
    ]);
    assert_eq!(hit_entries(&document), [(SESSION_B, "b01")]);
    assert_summary(
        &document,
        1,
        &DEFAULT_KINDS,
        &HARBOR_B_ONLY,
        claude_code_scope(1, json!({"project": "/Users/me/proj-b"})),
    );
}

#[test]
fn session_option_searches_only_that_session() {
    assert_summary(
        &run(&["search", "--keyword", "harbor", "--session", SESSION_B]),
        1,
        &DEFAULT_KINDS,
        &HARBOR_B_ONLY,
        claude_code_scope(1, json!({"session": SESSION_B})),
    );
}

#[test]
fn since_leaves_out_the_earlier_blocks_but_keeps_the_selected_files() {
    assert_summary(
        &run(&[
            "search",
            "--keyword",
            "harbor",
            "--since",
            "2026-01-02T00:00:00Z",
        ]),
        1,
        &DEFAULT_KINDS,
        &HARBOR_B_ONLY,
        claude_code_scope(2, json!({"since": "2026-01-02T00:00:00.000Z"})),
    );
}

#[test]
fn until_leaves_out_the_later_blocks() {
    let document = run(&[
        "search",
        "--keyword",
        "harbor",
        "--until",
        "2026-01-01T09:00:10Z",
    ]);
    assert_eq!(hit_entries(&document), [(SESSION_A, "a01")]);
    assert_summary(
        &document,
        1,
        &DEFAULT_KINDS,
        &[
            ("thinking", 2),
            ("tool_call", 1),
            ("tool_result", 1),
            ("custom_message", 0),
        ],
        claude_code_scope(2, json!({"until": "2026-01-01T09:00:10.000Z"})),
    );
}

#[test]
fn session_dir_searches_one_project_folder_without_its_subagent_transcripts() {
    let document = json_document(bare().args([
        "--session-dir",
        "fixtures/claude-code/projects/-Users-me-proj-a",
        "search",
        "--keyword",
        "harbor",
    ]));
    assert_summary(
        &document,
        3,
        &DEFAULT_KINDS,
        &[
            ("thinking", 2),
            ("tool_call", 1),
            ("tool_result", 1),
            ("custom_message", 1),
        ],
        claude_code_scope(1, json!({})),
    );
}

#[test]
fn the_active_claude_code_session_is_left_out_and_reported() {
    let document = json_document(command().env("CLAUDE_CODE_SESSION_ID", SESSION_A).args([
        "search",
        "--keyword",
        "harbor",
    ]));
    assert_summary(
        &document,
        1,
        &DEFAULT_KINDS,
        &HARBOR_B_ONLY,
        claude_code_scope(1, json!({"active_excluded": true})),
    );
}

fn assert_all_harbor_hits(document: &Value) {
    assert_eq!(hits(document).len(), 4, "{document}");
    assert_eq!(document["total"], 4, "{document}");
    assert_eq!(document["scope"], claude_code_scope(2, json!({})));
}

#[test]
fn the_sandpiper_variable_does_not_name_the_active_session_under_claude_code() {
    assert_all_harbor_hits(&json_document(
        command()
            .env("PI_SESSION_ID", SESSION_A)
            .args(["search", "--keyword", "harbor"]),
    ));
}

#[test]
fn include_active_keeps_the_active_session() {
    assert_all_harbor_hits(&json_document(
        command().env("CLAUDE_CODE_SESSION_ID", SESSION_A).args([
            "search",
            "--keyword",
            "harbor",
            "--include-active",
        ]),
    ));
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn without_root_the_claude_code_store_under_home_is_read() {
    let home = tempfile::tempdir().unwrap();
    copy_dir(
        std::path::Path::new(ROOT),
        &home.path().join(".claude/projects"),
    );
    assert_all_harbor_hits(&json_document(bare().env("HOME", home.path()).args([
        "search",
        "--keyword",
        "harbor",
    ])));
}

fn sessions_document() -> Value {
    json!({
        "schema_version": 1,
        "sessions": [
            {
                "session_id": SESSION_B,
                "last_activity": "2026-01-02T09:00:09.000Z",
                "last_entry_id": "b09",
                "started": "2026-01-02T09:00:01.000Z",
                "cwd": "/Users/me/proj-b",
                "name": "Garden survey",
                "user_messages": 2,
                "assistant_messages": 3,
                "first_user_snippet": "Harbor survey begins."
            },
            {
                "session_id": SESSION_A,
                "last_activity": "2026-01-01T09:00:20.000Z",
                "last_entry_id": "a20",
                "started": "2026-01-01T09:00:01.000Z",
                "cwd": "/Users/me/proj-a",
                "name": "Harbor planning",
                "user_messages": 4,
                "assistant_messages": 4,
                "first_user_snippet": "Plan the harbor garden."
            }
        ],
        "total": 2,
        "scope": claude_code_scope(2, json!({}))
    })
}

#[test]
fn sessions_prints_both_sessions_newest_first_with_names_counts_and_last_entries() {
    assert_eq!(run(&["sessions"]), sessions_document());
}

#[test]
fn show_prints_a_window_around_an_entry_with_blocks_of_several_kinds() {
    let document = show_window("a09", "1", "1");
    assert_eq!(
        document["entries"],
        json!([
            a07(),
            a09(),
            entry(
                "a10",
                "2026-01-01T09:00:10.000Z",
                json!([{"kind": "custom_message", "text": "Harbor meta note."}])
            )
        ])
    );
    assert_eq!(document["fork"], Value::Null);
}

#[test]
fn show_walks_towards_the_start_across_the_compaction_and_marks_it() {
    assert_eq!(
        show_window("a19", "2", "0")["entries"],
        json!([
            entry(
                "a13",
                "2026-01-01T09:00:13.000Z",
                json!([{"kind": "custom_message", "text": "markerqueuedother"}])
            ),
            a14(),
            compaction("a17", "2026-01-01T09:00:17.000Z"),
            a19()
        ])
    );
}

#[test]
fn show_walks_through_parallel_calls_and_all_results_in_both_directions() {
    for (anchor, before, after) in [("a03", "0", "2"), ("a09", "2", "0")] {
        let document = show_window(anchor, before, after);
        assert_eq!(document["fork"], Value::Null, "{anchor}");
        assert_eq!(
            document["entries"],
            json!([a03(), a07(), a09()]),
            "{anchor}"
        );
    }
}

#[test]
fn show_still_stops_at_a_real_fork_with_both_continuation_ids() {
    let directory = tempfile::tempdir().unwrap();
    let lines = [
        r#"{"type":"assistant","uuid":"reply","parentUuid":null,"timestamp":"2026-01-03T09:00:01.000Z","cwd":"/w","message":{"id":"m","content":[{"type":"text","text":"answer"}]}}"#,
        r#"{"type":"user","uuid":"left","parentUuid":"reply","timestamp":"2026-01-03T09:00:02.000Z","cwd":"/w","message":{"content":"first prompt"}}"#,
        r#"{"type":"user","uuid":"right","parentUuid":"reply","timestamp":"2026-01-03T09:00:03.000Z","cwd":"/w","message":{"content":"edited prompt"}}"#,
    ];
    std::fs::write(directory.path().join("fork.jsonl"), lines.join("\n")).unwrap();
    let document = json_document(bare().arg("--session-dir").arg(directory.path()).args([
        "show", "fork", "--around", "reply", "--before", "0", "--after", "5",
    ]));
    assert_eq!(
        document["entries"],
        json!([entry(
            "reply",
            "2026-01-03T09:00:01.000Z",
            json!([{"kind": "assistant", "text": "answer"}])
        )])
    );
    assert_eq!(
        document["fork"],
        json!({"entry_id": "reply", "children": ["left", "right"]})
    );
}

#[test]
fn show_anchors_on_an_entry_without_conversation_text() {
    assert_eq!(
        show_window("a15", "1", "1")["entries"],
        json!([
            a14(),
            entry("a15", "2026-01-01T09:00:15.000Z", json!([])),
            compaction("a17", "2026-01-01T09:00:17.000Z"),
            a19()
        ])
    );
}

#[test]
fn a_sessions_row_gives_the_ids_that_open_the_end_of_the_session() {
    let listing = run(&["sessions", "--project", "/Users/me/proj-a"]);
    let row = &listing["sessions"][0];
    let (session, entry_id) = (
        row["session_id"].as_str().unwrap(),
        row["last_entry_id"].as_str().unwrap(),
    );
    assert_eq!((session, entry_id), (SESSION_A, "a20"));
    assert_eq!(
        show_window(entry_id, "1", "1")["entries"],
        json!([
            a19(),
            entry(
                "a20",
                "2026-01-01T09:00:20.000Z",
                json!([{"kind": "assistant", "text": "Harbor wrap-up."}])
            )
        ])
    );
}

#[test]
fn the_pi_harness_finds_nothing_in_claude_code_files() {
    let document = json_document(scrubbed_command().args([
        "--harness",
        "pi",
        "--root",
        ROOT,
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
            ("tool_result", 0),
            ("custom_message", 0),
        ],
        scope("pi", 2, json!({})),
    );
}

#[test]
fn the_pi_harness_still_finds_three_harbor_matches_in_the_pi_fixtures() {
    let document = json_document(scrubbed_command().args([
        "--root",
        "fixtures/sessions",
        "search",
        "--keyword",
        "harbor",
    ]));
    assert_eq!(hits(&document).len(), 3, "{document}");
    assert_eq!(document["total"], 3);
    assert_eq!(document["scope"], scope("pi", 2, json!({})));
}

fn pi_session_file() -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        format!(
            r#"{{"type":"custom","customType":"my-ext/link","data":{{"sessionId":"{SESSION_A}"}}}}"#
        ),
    )
    .unwrap();
    file
}

#[test]
fn claude_code_does_not_read_the_pi_session_file() {
    let file = pi_session_file();
    let missing = file.path().with_extension("missing");
    for path in [file.path().as_os_str(), missing.as_os_str(), "".as_ref()] {
        let search = json_document(command().env("PI_SESSION_FILE", path).args([
            "search",
            "--keyword",
            "harbor",
        ]));
        assert_eq!(search["scope"], claude_code_scope(2, json!({})));
        assert_eq!(
            json_document(command().env("PI_SESSION_FILE", path).arg("sessions")),
            sessions_document()
        );
    }
}

#[test]
fn claude_code_session_id_alone_names_the_active_session() {
    let file = pi_session_file();
    let document = json_document(
        command()
            .env("PI_SESSION_FILE", file.path())
            .env("CLAUDE_CODE_SESSION_ID", SESSION_B)
            .args(["search", "--keyword", "harbor"]),
    );
    assert_eq!(
        document["scope"],
        claude_code_scope(1, json!({"active_excluded": true}))
    );
}

#[test]
fn pi_ignores_the_active_session_file() {
    let file = pi_session_file();
    for path in [
        file.path().to_path_buf(),
        file.path().with_extension("missing"),
    ] {
        let document = json_document(scrubbed_command().env("PI_SESSION_FILE", path).args([
            "--harness",
            "pi",
            "--root",
            "fixtures/sessions",
            "search",
            "--keyword",
            "harbor",
        ]));
        assert_eq!(document["scope"], scope("pi", 2, json!({})));
    }
}
