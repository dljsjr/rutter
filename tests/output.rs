fn snippet(text: &str, terms: &[&str]) -> String {
    let anchor = rutter::rank::terms(&terms.join(" "))
        .ok()
        .and_then(|terms| rutter::rank::first_match(&rutter::rank::Matcher::new(&terms), text));
    rutter::output::snippet(text, anchor)
}

#[test]
fn whitespace_runs_become_one_space() {
    assert_eq!(snippet("one\t\ntwo   three", &[]), "one two three");
}

#[test]
fn long_text_with_early_term_has_trailing_ellipsis() {
    let text = format!("term{}", "x".repeat(200));
    assert_eq!(
        snippet(&text, &["term"]),
        format!("{}…", "term".to_owned() + &"x".repeat(156))
    );
}

#[test]
fn middle_term_has_sixty_characters_of_context_and_both_ellipses() {
    let text = format!("{}term{}", "x".repeat(100), "y".repeat(150));
    assert_eq!(
        snippet(&text, &["term"]),
        format!("…{}term{}…", "x".repeat(60), "y".repeat(96))
    );
}

#[test]
fn one_hit_renders_exactly() {
    use rutter::block::Kind;
    use rutter::output::{Hit, render};
    let hits = [Hit::new(
        "s1",
        "e1",
        "2026-01-01",
        Kind::Assistant,
        Some(1.875),
        "hello".into(),
    )];
    assert_eq!(
        render(&hits, 1, &[Kind::User, Kind::Assistant], &[]),
        "1. 2026-01-01  assistant  session s1  entry e1  score 1.88
    hello

1 match in user, assistant.
"
    );
}

#[test]
fn an_unscored_hit_omits_its_text_score_but_serializes_null() {
    use rutter::block::Kind;
    use rutter::output::{Hit, render};
    let hit = Hit::new(
        "s1",
        "e1",
        "2026-01-01",
        Kind::Assistant,
        None,
        "hello".into(),
    );
    assert_eq!(
        serde_json::to_string(&hit).unwrap(),
        "{\"session_id\":\"s1\",\"entry_id\":\"e1\",\"timestamp\":\"2026-01-01\",\"kind\":\"assistant\",\"score\":null,\"snippet\":\"hello\"}"
    );
    assert_eq!(
        render(&[hit], 1, &[Kind::Assistant], &[]),
        "1. 2026-01-01  assistant  session s1  entry e1\n    hello\n\n1 match in assistant.\n"
    );
}

#[test]
fn short_text_is_returned_whole() {
    assert_eq!(snippet("short text", &["text"]), "short text");
}

#[test]
fn term_near_end_has_only_leading_ellipsis() {
    let text = format!("{}term!", "x".repeat(120));
    assert_eq!(
        snippet(&text, &["term"]),
        format!("…{}term!", "x".repeat(60))
    );
}

#[test]
fn snippet_contains_at_most_160_text_characters() {
    assert_eq!(snippet(&"x".repeat(160), &[]), "x".repeat(160));
    assert_eq!(
        snippet(&"x".repeat(161), &[]),
        format!("{}…", "x".repeat(160))
    );
}

#[test]
fn earliest_of_multiple_terms_wins_regardless_of_order() {
    let text = format!(
        "{}first{}second{}",
        "x".repeat(70),
        "y".repeat(90),
        "z".repeat(100)
    );
    assert_eq!(
        snippet(&text, &["second", "first"]),
        format!("…{}first{}secon…", "x".repeat(60), "y".repeat(90))
    );
}

#[test]
fn term_matching_ignores_text_case() {
    let text = format!("{}TeRm!", "x".repeat(100));
    assert_eq!(
        snippet(&text, &["term"]),
        format!("…{}TeRm!", "x".repeat(60))
    );
}

#[test]
fn no_occurrence_starts_at_beginning() {
    assert_eq!(
        snippet(&"a".repeat(170), &["missing"]),
        format!("{}…", "a".repeat(160))
    );
}

#[test]
fn multibyte_text_is_cut_at_character_boundaries() {
    assert_eq!(
        snippet(&"🦊".repeat(170), &[]),
        format!("{}…", "🦊".repeat(160))
    );
}

#[test]
fn expanding_lowercase_before_term_preserves_character_position() {
    let text = format!("İ{}term!", "x".repeat(90));
    assert_eq!(
        snippet(&text, &["term"]),
        format!("…{}term!", "x".repeat(60))
    );
}

#[test]
fn no_hits_and_no_matches_renders_only_summary() {
    assert_eq!(
        rutter::output::render(
            &[],
            0,
            &[rutter::block::Kind::User, rutter::block::Kind::Assistant],
            &[]
        ),
        "No matches in user, assistant.\n"
    );
}

#[test]
fn multiple_hits_have_ranks_and_plural_summary() {
    use rutter::block::Kind;
    use rutter::output::{Hit, render};
    let hits = [
        Hit::new("s", "e", "t", Kind::User, Some(2.0), "a".into()),
        Hit::new("s", "e", "t", Kind::User, Some(0.5), "b".into()),
    ];
    assert_eq!(
        render(&hits, 2, &[Kind::User, Kind::Assistant], &[]),
        "1. t  user  session s  entry e  score 2.00\n    a\n\n2. t  user  session s  entry e  score 0.50\n    b\n\n2 matches in user, assistant.\n"
    );
    assert_eq!(
        render(&hits, 5, &[Kind::User, Kind::Assistant], &[]),
        "1. t  user  session s  entry e  score 2.00\n    a\n\n2. t  user  session s  entry e  score 0.50\n    b\n\nShowing 2 of 5 matches in user, assistant.\n"
    );
}

#[test]
fn match_inside_expanded_lowercase_maps_to_original_character() {
    let text = format!("{}İ!", "x".repeat(80));
    assert_eq!(
        snippet(&text, &["\u{0307}"]),
        format!("…{}İ!", "x".repeat(60))
    );
}

#[test]
fn summary_names_searched_kinds_in_every_form() {
    use rutter::{
        block::Kind,
        output::{Hit, render},
    };
    let hits = [Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into())];
    let searched = [Kind::User, Kind::Thinking];
    assert_eq!(
        render(&[], 0, &searched, &[]),
        "No matches in user, thinking.
"
    );
    assert!(render(&hits, 1, &searched, &[]).ends_with(
        "1 match in user, thinking.
"
    ));
    assert!(render(&hits, 2, &searched, &[]).ends_with(
        "Showing 1 of 2 matches in user, thinking.
"
    ));
    assert!(render(&hits, 1, &[Kind::User], &[]).ends_with(
        "1 match in user.
"
    ));
    let hits = [
        Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into()),
        Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into()),
    ];
    assert!(render(&hits, 2, &searched, &[]).ends_with(
        "2 matches in user, thinking.
"
    ));
}

#[test]
fn empty_not_searched_adds_no_line() {
    use rutter::{block::Kind, output::render};
    assert_eq!(
        render(&[], 0, &[Kind::User], &[]),
        "No matches in user.
"
    );
}

#[test]
fn one_unsearched_kind_is_printed() {
    use rutter::{
        block::Kind,
        output::{NotSearched, render},
    };
    assert_eq!(
        render(
            &[],
            0,
            &[Kind::User],
            &[NotSearched {
                kind: Kind::Thinking,
                count: 1
            }]
        ),
        "No matches in user.
Not searched: thinking 1.
"
    );
}

#[test]
fn multiple_unsearched_kinds_and_counts_are_printed() {
    use rutter::{
        block::Kind,
        output::{NotSearched, render},
    };
    assert_eq!(
        render(
            &[],
            0,
            &[Kind::User],
            &[
                NotSearched {
                    kind: Kind::Thinking,
                    count: 1
                },
                NotSearched {
                    kind: Kind::ToolResult,
                    count: 2
                }
            ]
        ),
        "No matches in user.
Not searched: thinking 1, tool_result 2.
"
    );
}

#[test]
fn unsearched_zero_count_is_printed() {
    use rutter::{
        block::Kind,
        output::{NotSearched, render},
    };
    assert_eq!(
        render(
            &[],
            0,
            &[Kind::User],
            &[NotSearched {
                kind: Kind::Assistant,
                count: 0
            }]
        ),
        "No matches in user.
Not searched: assistant 0.
"
    );
}

#[test]
fn not_searched_follows_single_match_summary() {
    use rutter::{
        block::Kind,
        output::{Hit, NotSearched, render},
    };
    let hit = Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into());
    assert_eq!(
        render(
            &[hit],
            1,
            &[Kind::User],
            &[NotSearched {
                kind: Kind::Thinking,
                count: 1
            }]
        ),
        "1. t  user  session s  entry e  score 1.00
    x

1 match in user.
Not searched: thinking 1.
"
    );
}

#[test]
fn not_searched_follows_plural_match_summary() {
    use rutter::{
        block::Kind,
        output::{Hit, NotSearched, render},
    };
    let hits = [
        Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into()),
        Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into()),
    ];
    assert_eq!(
        render(
            &hits,
            2,
            &[Kind::User],
            &[NotSearched {
                kind: Kind::Thinking,
                count: 1
            }]
        ),
        "1. t  user  session s  entry e  score 1.00
    x

2. t  user  session s  entry e  score 1.00
    x

2 matches in user.
Not searched: thinking 1.
"
    );
}

#[test]
fn not_searched_follows_limited_match_summary() {
    use rutter::{
        block::Kind,
        output::{Hit, NotSearched, render},
    };
    let hit = Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into());
    assert_eq!(
        render(
            &[hit],
            2,
            &[Kind::User],
            &[NotSearched {
                kind: Kind::Thinking,
                count: 1
            }]
        ),
        "1. t  user  session s  entry e  score 1.00
    x

Showing 1 of 2 matches in user.
Not searched: thinking 1.
"
    );
}

#[test]
fn empty_selection_scope_keeps_null_filters_and_false_exclusion() {
    let report = rutter::output::selection_scope(
        rutter::harness::Harness::Pi,
        &rutter::scope::Selection {
            files: vec![],
            active_excluded: false,
        },
        &rutter::scope::Scope {
            nested: false,
            target: rutter::scope::Target::All,
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
        },
        &rutter::time::TimeRange::default(),
    );
    assert_eq!(
        serde_json::to_string(&report).unwrap(),
        "{\"sessions\":0,\"harness\":\"pi\",\"project\":null,\"exclude_projects\":[],\"session\":null,\"since\":null,\"until\":null,\"nested\":false,\"active_excluded\":false}"
    );
}

#[test]
fn selection_scope_serializes_every_scope_line_fact_in_order() {
    use rutter::harness::Harness;
    use rutter::output::selection_scope;
    use rutter::scope::{Project, Scope, Selection, SessionFile, Target};
    use rutter::time::TimeRange;
    let selection = Selection {
        files: vec![SessionFile {
            path: "session.jsonl".into(),
            session_id: "chosen".into(),
            project_dir: None,
            parent: None,
        }],
        active_excluded: true,
    };
    let range = TimeRange {
        since: Some(rutter::time::since("2026-01-01T09:00:00Z", &jiff::tz::TimeZone::UTC).unwrap()),
        until: Some(rutter::time::until("2026-01-02T09:00:00Z", &jiff::tz::TimeZone::UTC).unwrap()),
    };
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        for (target, project, session) in [
            (Target::All, None, None),
            (Target::Session("chosen".into()), None, Some("chosen")),
            (
                Target::Project(
                    Project::resolve(
                        harness,
                        std::path::Path::new("project"),
                        std::path::Path::new("/work"),
                        None,
                    )
                    .unwrap(),
                ),
                Some("/work/project"),
                None,
            ),
        ] {
            let scope = Scope {
                nested: true,
                target,
                exclude_projects: vec![],
                active: vec![],
                active_file: None,
            };
            let report = selection_scope(harness, &selection, &scope, &range);
            assert_eq!(
                serde_json::to_string(&report).unwrap(),
                format!(
                    "{{\"sessions\":1,\"harness\":\"{harness}\",\"project\":{},\"exclude_projects\":[],\"session\":{},\"since\":\"2026-01-01T09:00:00.000Z\",\"until\":\"2026-01-02T09:00:00.000Z\",\"nested\":true,\"active_excluded\":true}}",
                    serde_json::to_string(&project).unwrap(),
                    serde_json::to_string(&session).unwrap()
                )
            );
        }
    }
}

mod selection_scope_text {
    use rutter::output::{scope_line, selection_scope};
    use rutter::scope::{Project, Scope, Selection, SessionFile, Target};
    use rutter::time::TimeRange;
    use std::path::Path;

    fn selection() -> Selection {
        Selection {
            files: vec![SessionFile {
                path: "session.jsonl".into(),
                session_id: "abc".into(),
                project_dir: None,
                parent: None,
            }],
            active_excluded: false,
        }
    }

    #[test]
    fn excluded_active_session_comes_from_the_selection() {
        let scope = Scope {
            nested: false,
            target: Target::All,
            exclude_projects: vec![],
            active: vec!["active".into()],
            active_file: None,
        };
        assert_eq!(
            scope_line(&selection_scope(
                rutter::harness::Harness::Pi,
                &selection(),
                &scope,
                &TimeRange::default()
            )),
            "Scope: 1 session; harness pi.\n"
        );
        let selection = Selection {
            active_excluded: true,
            ..selection()
        };
        assert_eq!(
            scope_line(&selection_scope(
                rutter::harness::Harness::Pi,
                &selection,
                &scope,
                &TimeRange::default()
            )),
            "Scope: 1 session; harness pi; active session excluded.\n"
        );
    }

    #[test]
    fn both_bounds_use_the_stored_utc_text() {
        let zone = jiff::tz::TimeZone::UTC;
        let range = TimeRange {
            since: Some(rutter::time::since("2026-01-01T09:00:00Z", &zone).unwrap()),
            until: Some(rutter::time::until("2026-01-02T09:00:00Z", &zone).unwrap()),
        };
        let scope = Scope {
            nested: false,
            target: Target::All,
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
        };
        assert_eq!(
            scope_line(&selection_scope(
                rutter::harness::Harness::Pi,
                &selection(),
                &scope,
                &range
            )),
            "Scope: 1 session; harness pi; since 2026-01-01T09:00:00.000Z; until 2026-01-02T09:00:00.000Z.\n"
        );
    }

    #[test]
    fn scope_reports_the_resolved_pattern_and_excluded_values_in_order() {
        use rutter::harness::Harness;
        let project = |value: &str| {
            Project::resolve(
                Harness::Pi,
                Path::new(value),
                Path::new("/work"),
                Some(Path::new("/home/me")),
            )
            .unwrap()
        };
        let scope = Scope {
            target: Target::Project(project("~/proj-*")),
            exclude_projects: vec![project("./tmp/../z?"), project("~/proj-b")],
            active: vec![],
            active_file: None,
            nested: false,
        };
        let report = selection_scope(Harness::Pi, &selection(), &scope, &TimeRange::default());
        assert_eq!(
            scope_line(&report),
            "Scope: 1 session; harness pi; project /home/me/proj-*; excluding /work/z?, /home/me/proj-b.\n"
        );
        assert_eq!(
            serde_json::to_string(&report).unwrap(),
            r#"{"sessions":1,"harness":"pi","project":"/home/me/proj-*","exclude_projects":["/work/z?","/home/me/proj-b"],"session":null,"since":null,"until":null,"nested":false,"active_excluded":false}"#
        );
    }

    #[test]
    fn session_uses_the_target_id() {
        let scope = Scope {
            nested: false,
            target: Target::Session("chosen".into()),
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
        };
        assert_eq!(
            scope_line(&selection_scope(
                rutter::harness::Harness::Pi,
                &selection(),
                &scope,
                &TimeRange::default()
            )),
            "Scope: 1 session; harness pi; session chosen.\n"
        );
    }

    #[test]
    fn project_uses_the_resolved_path_and_selected_file_count() {
        let scope = Scope {
            nested: false,
            target: Target::Project(
                Project::resolve(
                    rutter::harness::Harness::Pi,
                    Path::new("./project"),
                    Path::new("/work"),
                    None,
                )
                .unwrap(),
            ),
            exclude_projects: vec![],
            active: vec![],
            active_file: None,
        };
        assert_eq!(
            scope_line(&selection_scope(
                rutter::harness::Harness::Pi,
                &selection(),
                &scope,
                &TimeRange::default()
            )),
            "Scope: 1 session; harness pi; project /work/project.\n"
        );
    }
}

mod scope_line {
    use rutter::output::{ScopeLine, scope_line};

    fn base(sessions: usize) -> ScopeLine {
        ScopeLine {
            sessions,
            harness: rutter::harness::Harness::Pi,
            project: None,
            exclude_projects: vec![],
            session: None,
            since: None,
            until: None,
            nested: false,
            active_excluded: false,
        }
    }

    #[test]
    fn zero_sessions_is_plural() {
        assert_eq!(scope_line(&base(0)), "Scope: 0 sessions; harness pi.\n");
    }

    #[test]
    fn one_session_is_singular() {
        assert_eq!(scope_line(&base(1)), "Scope: 1 session; harness pi.\n");
    }

    #[test]
    fn two_sessions_is_plural() {
        assert_eq!(scope_line(&base(2)), "Scope: 2 sessions; harness pi.\n");
    }

    #[test]
    fn project_clause_alone() {
        let line = ScopeLine {
            project: Some("/Users/me/proj-b".into()),
            ..base(1)
        };
        assert_eq!(
            scope_line(&line),
            "Scope: 1 session; harness pi; project /Users/me/proj-b.\n"
        );
    }

    #[test]
    fn session_clause_alone() {
        let line = ScopeLine {
            session: Some("abc".into()),
            ..base(1)
        };
        assert_eq!(
            scope_line(&line),
            "Scope: 1 session; harness pi; session abc.\n"
        );
    }

    #[test]
    fn since_clause_alone() {
        let line = ScopeLine {
            since: Some("2026-01-02T06:00:00.000Z".into()),
            ..base(2)
        };
        assert_eq!(
            scope_line(&line),
            "Scope: 2 sessions; harness pi; since 2026-01-02T06:00:00.000Z.\n"
        );
    }

    #[test]
    fn until_clause_alone() {
        let line = ScopeLine {
            until: Some("2026-01-02T06:00:00.000Z".into()),
            ..base(2)
        };
        assert_eq!(
            scope_line(&line),
            "Scope: 2 sessions; harness pi; until 2026-01-02T06:00:00.000Z.\n"
        );
    }

    #[test]
    fn nested_clause_follows_filters_and_precedes_active_exclusion() {
        for (line, expected) in [
            (
                ScopeLine {
                    nested: true,
                    ..base(1)
                },
                "Scope: 1 session; harness pi; nested sessions included.\n",
            ),
            (
                ScopeLine {
                    nested: true,
                    active_excluded: true,
                    ..base(1)
                },
                "Scope: 1 session; harness pi; nested sessions included; active session excluded.\n",
            ),
            (
                ScopeLine {
                    project: Some("/p".into()),
                    session: Some("s".into()),
                    since: Some("A".into()),
                    until: Some("B".into()),
                    nested: true,
                    active_excluded: true,
                    ..base(1)
                },
                "Scope: 1 session; harness pi; project /p; session s; since A; until B; nested sessions included; active session excluded.\n",
            ),
        ] {
            assert_eq!(scope_line(&line), expected);
        }
    }

    #[test]
    fn active_excluded_clause_alone() {
        let line = ScopeLine {
            active_excluded: true,
            ..base(1)
        };
        assert_eq!(
            scope_line(&line),
            "Scope: 1 session; harness pi; active session excluded.\n"
        );
    }

    #[test]
    fn all_clauses_appear_in_the_specified_order() {
        let line = ScopeLine {
            sessions: 3,
            harness: rutter::harness::Harness::Pi,
            project: Some("/p*".into()),
            exclude_projects: vec!["/tmp/*".into(), "/private/a".into()],
            session: Some("s".into()),
            since: Some("A".into()),
            until: Some("B".into()),
            nested: false,
            active_excluded: true,
        };
        assert_eq!(
            scope_line(&line),
            "Scope: 3 sessions; harness pi; project /p*; excluding /tmp/*, /private/a; session s; since A; until B; active session excluded.\n"
        );
    }
}

#[test]
fn match_found_only_after_normalization_is_centred() {
    let text = format!("{}ＨＡＲＢＯＲ{}", "x".repeat(100), "y".repeat(150));
    assert_eq!(
        snippet(&text, &["harbor"]),
        format!("…{}ＨＡＲＢＯＲ{}…", "x".repeat(60), "y".repeat(94))
    );
}

#[test]
fn characters_that_expand_when_normalized_do_not_shift_the_match() {
    let text = format!("{}term!{}", "ﬃ".repeat(100), "y".repeat(150));
    assert_eq!(
        snippet(&text, &["term"]),
        format!("…{}term!{}…", "ﬃ".repeat(60), "y".repeat(95))
    );
}

#[test]
fn match_across_a_base_letter_and_a_combining_mark_is_found() {
    let text = format!("{}cafe\u{301}!{}", "x".repeat(100), "y".repeat(150));
    assert_eq!(
        snippet(&text, &["café"]),
        format!("…{}cafe\u{301}!{}…", "x".repeat(60), "y".repeat(94))
    );
}

#[test]
fn whitespace_collapsed_before_the_match_does_not_shift_the_window() {
    let text = format!(
        "{}{}term{}",
        "\n".repeat(300),
        "x".repeat(100),
        "y".repeat(150)
    );
    assert_eq!(
        snippet(&text, &["term"]),
        format!("…{}term{}…", "x".repeat(60), "y".repeat(96))
    );
}

#[test]
fn hit_serializes_its_coordinates_in_order_with_the_score_as_the_text_shows_it() {
    use rutter::block::Kind;
    use rutter::output::Hit;
    assert_eq!(
        serde_json::to_string(&Hit::new(
            "s1",
            "e1",
            "2026-01-01",
            Kind::ToolResult,
            Some(1.875),
            "hello".into()
        ))
        .unwrap(),
        "{\"session_id\":\"s1\",\"entry_id\":\"e1\",\"timestamp\":\"2026-01-01\",\"kind\":\"tool_result\",\"score\":1.88,\"snippet\":\"hello\"}"
    );
}
