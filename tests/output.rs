// insta ignores whitespace at the end of a snapshot, so the snapshot marks
// where the text ends.
fn marked_end(text: String) -> String {
    text + "<end>"
}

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
    insta::assert_snapshot!(marked_end(render(
        &hits,
        1,
        &[Kind::User, Kind::Assistant],
        &[]
    )));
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
    insta::assert_snapshot!(serde_json::to_string(&hit).unwrap());
    insta::assert_snapshot!(marked_end(render(&[hit], 1, &[Kind::Assistant], &[])));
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
    insta::assert_snapshot!(marked_end(rutter::output::render(
        &[],
        0,
        &[rutter::block::Kind::User, rutter::block::Kind::Assistant],
        &[]
    )));
}

#[test]
fn multiple_hits_have_ranks_and_plural_summary() {
    use rutter::block::Kind;
    use rutter::output::{Hit, render};
    let hits = [
        Hit::new("s", "e", "t", Kind::User, Some(2.0), "a".into()),
        Hit::new("s", "e", "t", Kind::User, Some(0.5), "b".into()),
    ];
    insta::assert_snapshot!(marked_end(render(
        &hits,
        2,
        &[Kind::User, Kind::Assistant],
        &[]
    )));
    insta::assert_snapshot!(marked_end(render(
        &hits,
        5,
        &[Kind::User, Kind::Assistant],
        &[]
    )));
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
    let one = [Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into())];
    let two = [
        Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into()),
        Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into()),
    ];
    let searched = [Kind::User, Kind::Thinking];
    let forms = [
        render(&[], 0, &searched, &[]),
        render(&one, 1, &searched, &[]),
        render(&one, 2, &searched, &[]),
        render(&one, 1, &[Kind::User], &[]),
        render(&two, 2, &searched, &[]),
    ];
    insta::assert_snapshot!(forms.map(marked_end).join("\n"));
}

#[test]
fn empty_not_searched_adds_no_line() {
    use rutter::{block::Kind, output::render};
    insta::assert_snapshot!(marked_end(render(&[], 0, &[Kind::User], &[])));
}

#[test]
fn one_unsearched_kind_is_printed() {
    use rutter::{
        block::Kind,
        output::{NotSearched, render},
    };
    insta::assert_snapshot!(marked_end(render(
        &[],
        0,
        &[Kind::User],
        &[NotSearched {
            kind: Kind::Thinking,
            count: 1
        }]
    )));
}

#[test]
fn multiple_unsearched_kinds_and_counts_are_printed() {
    use rutter::{
        block::Kind,
        output::{NotSearched, render},
    };
    insta::assert_snapshot!(marked_end(render(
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
    )));
}

#[test]
fn unsearched_zero_count_is_printed() {
    use rutter::{
        block::Kind,
        output::{NotSearched, render},
    };
    insta::assert_snapshot!(marked_end(render(
        &[],
        0,
        &[Kind::User],
        &[NotSearched {
            kind: Kind::Assistant,
            count: 0
        }]
    )));
}

#[test]
fn not_searched_follows_single_match_summary() {
    use rutter::{
        block::Kind,
        output::{Hit, NotSearched, render},
    };
    let hit = Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into());
    insta::assert_snapshot!(marked_end(render(
        &[hit],
        1,
        &[Kind::User],
        &[NotSearched {
            kind: Kind::Thinking,
            count: 1
        }]
    )));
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
    insta::assert_snapshot!(marked_end(render(
        &hits,
        2,
        &[Kind::User],
        &[NotSearched {
            kind: Kind::Thinking,
            count: 1
        }]
    )));
}

#[test]
fn not_searched_follows_limited_match_summary() {
    use rutter::{
        block::Kind,
        output::{Hit, NotSearched, render},
    };
    let hit = Hit::new("s", "e", "t", Kind::User, Some(1.0), "x".into());
    insta::assert_snapshot!(marked_end(render(
        &[hit],
        2,
        &[Kind::User],
        &[NotSearched {
            kind: Kind::Thinking,
            count: 1
        }]
    )));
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
    insta::assert_snapshot!(serde_json::to_string(&report).unwrap());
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
    let mut serialized = Vec::new();
    for harness in [Harness::Pi, Harness::ClaudeCode] {
        for target in [
            Target::All,
            Target::Session("chosen".into()),
            Target::Project(
                Project::resolve(
                    harness,
                    std::path::Path::new("project"),
                    std::path::Path::new("/work"),
                    None,
                )
                .unwrap(),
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
            serialized.push(serde_json::to_string(&report).unwrap());
        }
    }
    insta::assert_snapshot!(serialized.join("\n"));
}

mod selection_scope_text {
    use super::marked_end;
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
        insta::assert_snapshot!(marked_end(scope_line(&selection_scope(
            rutter::harness::Harness::Pi,
            &selection(),
            &scope,
            &TimeRange::default()
        ))));
        let selection = Selection {
            active_excluded: true,
            ..selection()
        };
        insta::assert_snapshot!(marked_end(scope_line(&selection_scope(
            rutter::harness::Harness::Pi,
            &selection,
            &scope,
            &TimeRange::default()
        ))));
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
        insta::assert_snapshot!(marked_end(scope_line(&selection_scope(
            rutter::harness::Harness::Pi,
            &selection(),
            &scope,
            &range
        ))));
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
        insta::assert_snapshot!(marked_end(scope_line(&report)));
        insta::assert_snapshot!(serde_json::to_string(&report).unwrap());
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
        insta::assert_snapshot!(marked_end(scope_line(&selection_scope(
            rutter::harness::Harness::Pi,
            &selection(),
            &scope,
            &TimeRange::default()
        ))));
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
        insta::assert_snapshot!(marked_end(scope_line(&selection_scope(
            rutter::harness::Harness::Pi,
            &selection(),
            &scope,
            &TimeRange::default()
        ))));
    }
}

mod scope_line {
    use super::marked_end;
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
        insta::assert_snapshot!(marked_end(scope_line(&base(0))));
    }

    #[test]
    fn one_session_is_singular() {
        insta::assert_snapshot!(marked_end(scope_line(&base(1))));
    }

    #[test]
    fn two_sessions_is_plural() {
        insta::assert_snapshot!(marked_end(scope_line(&base(2))));
    }

    #[test]
    fn project_clause_alone() {
        let line = ScopeLine {
            project: Some("/Users/me/proj-b".into()),
            ..base(1)
        };
        insta::assert_snapshot!(marked_end(scope_line(&line)));
    }

    #[test]
    fn session_clause_alone() {
        let line = ScopeLine {
            session: Some("abc".into()),
            ..base(1)
        };
        insta::assert_snapshot!(marked_end(scope_line(&line)));
    }

    #[test]
    fn since_clause_alone() {
        let line = ScopeLine {
            since: Some("2026-01-02T06:00:00.000Z".into()),
            ..base(2)
        };
        insta::assert_snapshot!(marked_end(scope_line(&line)));
    }

    #[test]
    fn until_clause_alone() {
        let line = ScopeLine {
            until: Some("2026-01-02T06:00:00.000Z".into()),
            ..base(2)
        };
        insta::assert_snapshot!(marked_end(scope_line(&line)));
    }

    #[test]
    fn nested_clause_follows_filters_and_precedes_active_exclusion() {
        for line in [
            ScopeLine {
                nested: true,
                ..base(1)
            },
            ScopeLine {
                nested: true,
                active_excluded: true,
                ..base(1)
            },
            ScopeLine {
                project: Some("/p".into()),
                session: Some("s".into()),
                since: Some("A".into()),
                until: Some("B".into()),
                nested: true,
                active_excluded: true,
                ..base(1)
            },
        ] {
            insta::assert_snapshot!(marked_end(scope_line(&line)));
        }
    }

    #[test]
    fn active_excluded_clause_alone() {
        let line = ScopeLine {
            active_excluded: true,
            ..base(1)
        };
        insta::assert_snapshot!(marked_end(scope_line(&line)));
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
        insta::assert_snapshot!(marked_end(scope_line(&line)));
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
    let hit = Hit::new(
        "s1",
        "e1",
        "2026-01-01",
        Kind::ToolResult,
        Some(1.875),
        "hello".into(),
    );
    insta::assert_snapshot!(serde_json::to_string(&hit).unwrap());
}
