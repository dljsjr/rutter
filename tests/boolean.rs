use rutter::boolean::BooleanQuery;
use rutter::error::{BooleanError, UsageError};

fn assert_invalid(query: &str, position: usize, reason: BooleanError) {
    assert_eq!(
        BooleanQuery::parse(query).unwrap_err(),
        UsageError::InvalidBoolean { position, reason },
        "{query:?}"
    );
}

#[test]
fn a_literal_matches_if_its_atom_is_present() {
    let query = BooleanQuery::parse("quota").unwrap();
    assert_eq!(query.atoms().len(), 1);
    assert_eq!(query.atoms()[0].text(), "quota");
    assert!(query.atoms()[0].is_positive());
    assert!(query.matches(|index| index == 0));
    assert!(!query.matches(|_| false));
}

#[test]
fn a_blank_expression_requires_an_operand_at_the_end() {
    for query in ["", " \t\u{2003}"] {
        assert_invalid(query, query.len(), BooleanError::ExpectedOperand);
    }
}

#[test]
fn adjacent_terms_require_an_explicit_operator_at_the_second_term() {
    assert_invalid("école\u{2003}quota", 9, BooleanError::ExpectedOperator);
}

#[test]
fn conjunction_requires_every_operand() {
    let query = BooleanQuery::parse("alpha AND beta AND gamma").unwrap();
    assert!(query.matches(|_| true));
    for absent in 0..3 {
        assert!(!query.matches(|index| index != absent));
    }
}

#[test]
fn conjunction_binds_more_tightly_than_disjunction() {
    let query = BooleanQuery::parse("alpha OR beta AND gamma OR delta").unwrap();
    for present in [&[0][..], &[1, 2], &[3]] {
        assert!(query.matches(|index| present.contains(&index)));
    }
    for present in [&[][..], &[1], &[2]] {
        assert!(!query.matches(|index| present.contains(&index)));
    }
}

#[test]
fn parentheses_override_precedence_and_delimit_tokens() {
    let query = BooleanQuery::parse("(alpha OR beta)AND gamma").unwrap();
    assert!(!query.matches(|index| index == 0));
    assert!(!query.matches(|index| index == 2));
    assert!(query.matches(|index| index == 0 || index == 2));
    assert!(query.matches(|index| index == 1 || index == 2));
}

#[test]
fn parentheses_are_limited_to_32_levels() {
    let nested = |depth| format!("{}quota{}", "(".repeat(depth), ")".repeat(depth));
    let query = BooleanQuery::parse(&nested(32)).unwrap();
    assert!(query.matches(|_| true));
    assert_invalid(&nested(33), 32, BooleanError::TooDeep { limit: 32 });
}

#[test]
fn a_flat_expression_is_limited_to_256_tokens_even_with_duplicate_terms() {
    let accepted = format!("{}quota", "quota AND ".repeat(127));
    let query = BooleanQuery::parse(&accepted).unwrap();
    assert!(query.matches(|_| true));
    let prefix = format!("{accepted} AND ");
    assert_invalid(
        &format!("{prefix}quota"),
        prefix.len(),
        BooleanError::TooManyTokens { limit: 256 },
    );
}

#[test]
fn a_negative_only_expression_matches_absence_and_has_no_positive_atom() {
    let query = BooleanQuery::parse("NOT quota").unwrap();
    assert_eq!(query.atoms().len(), 1);
    assert!(!query.atoms()[0].is_positive());
    assert!(query.matches(|_| false));
    assert!(!query.matches(|_| true));
}

#[test]
fn double_negation_matches_presence_and_is_positive() {
    let query = BooleanQuery::parse("NOT NOT quota").unwrap();
    assert!(query.atoms()[0].is_positive());
    assert!(query.matches(|_| true));
    assert!(!query.matches(|_| false));
}

#[test]
fn negation_binds_before_and_unless_a_group_is_its_operand() {
    let flat = BooleanQuery::parse("NOT quota AND fixture").unwrap();
    let grouped = BooleanQuery::parse("NOT(quota AND fixture)").unwrap();
    assert!(!flat.matches(|_| false));
    assert!(grouped.matches(|_| false));
    assert!(flat.atoms()[1].is_positive());
    assert!(!grouped.atoms()[1].is_positive());
}

#[test]
fn not_and_parentheses_share_the_nesting_limit() {
    let query = |not_count| format!("({}quota)", "NOT ".repeat(not_count));
    assert!(BooleanQuery::parse(&query(31)).unwrap().matches(|_| false));
    assert_invalid(&query(32), 125, BooleanError::TooDeep { limit: 32 });
}

#[test]
fn duplicate_normalized_atoms_share_an_index_and_keep_any_positive_occurrence() {
    for expr in [
        "NOT ＱＵＯＴＡ AND quota OR fixture",
        "quota AND NOT ＱＵＯＴＡ OR fixture",
    ] {
        let query = BooleanQuery::parse(expr).unwrap();
        assert_eq!(query.atoms().len(), 2);
        assert_eq!(query.atoms()[0].text(), "quota");
        assert!(query.atoms()[0].is_positive());
        assert_eq!(query.atoms()[1].text(), "fixture");
        assert!(query.matches(|index| index == 1));
        assert!(!query.matches(|index| index == 0));
        assert!(!query.matches(|_| false));
    }
}

#[test]
fn a_missing_closing_parenthesis_reports_end_and_the_opening_byte() {
    let query = "école AND (quota ";
    assert_invalid(
        query,
        query.len(),
        BooleanError::MissingClose { opening: 11 },
    );
}

#[test]
fn an_extra_closing_parenthesis_reports_its_byte() {
    assert_invalid("(quota))", 7, BooleanError::UnexpectedClose);
}

#[test]
fn reserved_operators_and_empty_groups_cannot_supply_an_operand() {
    for (query, position) in [
        ("AND", 0),
        ("OR quota", 0),
        ("quota AND ", 10),
        ("quota AND OR fixture", 10),
        ("quota OR NOT", 12),
        ("()", 1),
        ("(quota OR )", 10),
    ] {
        assert_invalid(query, position, BooleanError::ExpectedOperand);
    }
}

#[test]
fn uppercase_reserved_words_are_recognized_before_literal_normalization() {
    for (source, text) in [
        ("or", "or"),
        ("And", "and"),
        ("ＯＲ", "or"),
        ("ＡＮＤ", "and"),
        ("ＮＯＴ", "not"),
        ("ORbit", "orbit"),
        ("AND!", "and!"),
        ("ＮＯＴ（ÉＣＯＬＥ）", "not(école)"),
        (r"C:\src", r"c:\src"),
    ] {
        let query = BooleanQuery::parse(source).unwrap();
        assert_eq!(query.atoms().len(), 1);
        assert_eq!(query.atoms()[0].text(), text);
        assert!(query.matches(|index| index == 0));
    }
}

#[test]
fn a_phrase_keeps_punctuation_and_exact_whitespace_after_normalization() {
    let query = BooleanQuery::parse("\"Rate \u{00a0}LIMIT,(quota)\tOR\" OR fixture").unwrap();
    assert_eq!(query.atoms().len(), 2);
    assert_eq!(query.atoms()[0].text(), "rate  limit,(quota)\tor");
    assert!(query.matches(|index| index == 0));
}

#[test]
fn an_unclosed_phrase_reports_the_opening_quote_byte() {
    assert_invalid("é OR \"quota", 6, BooleanError::UnclosedPhrase);
}

#[test]
fn a_phrase_cannot_be_empty_but_can_contain_only_whitespace() {
    assert_invalid(r#"quota OR """#, 9, BooleanError::EmptyPhrase);
    let query = BooleanQuery::parse("\" \t\"").unwrap();
    assert_eq!(query.atoms()[0].text(), " \t");
}

#[test]
fn quoted_backslashes_and_quotes_are_unescaped_before_normalization() {
    let query = BooleanQuery::parse(r#""É \"OR\" was in C:\\SRC" OR quota"#).unwrap();
    assert_eq!(query.atoms().len(), 2);
    assert_eq!(query.atoms()[0].text(), r#"é "or" was in c:\src"#);
    assert_eq!(query.atoms()[1].text(), "quota");
}

#[test]
fn an_unsupported_quoted_escape_reports_the_backslash_byte() {
    assert_invalid(
        r#"quota AND "é\ñ""#,
        13,
        BooleanError::InvalidEscape { found: 'ñ' },
    );
}

#[test]
fn a_trailing_quoted_backslash_reports_an_incomplete_escape() {
    assert_invalid("\"é\\", 3, BooleanError::IncompleteEscape);
}

#[test]
fn a_quoted_operator_is_an_atom_and_can_share_a_bare_terms_index() {
    let query = BooleanQuery::parse(r#""AND"OR and"#).unwrap();
    assert_eq!(query.atoms().len(), 1);
    assert_eq!(query.atoms()[0].text(), "and");
    assert!(query.matches(|index| index == 0));
    assert!(!query.matches(|_| false));
}

#[test]
fn phrases_and_parentheses_do_not_imply_conjunction() {
    for (query, position) in [
        (r#"quota"rate limit""#, 5),
        (r#""rate limit"quota"#, 12),
        ("quota(fixture)", 5),
        ("(quota)(fixture)", 7),
        ("(quota fixture)", 7),
        ("quota NOT fixture", 6),
    ] {
        assert_invalid(query, position, BooleanError::ExpectedOperator);
    }
}
