use rutter::error::UsageError;
use rutter::rank::{Matcher, Stats, Terms, first_match, terms};

fn scores(terms: &Terms, blocks: &[&str]) -> Vec<Option<f64>> {
    let matcher = Matcher::new(terms);
    let counted: Vec<_> = blocks
        .iter()
        .map(|text| matcher.count_block(text))
        .collect();
    let mut stats = Stats::new(terms);
    for block in &counted {
        stats.add(block);
    }
    let scorer = stats.scorer();
    counted.iter().map(|block| scorer.score(block)).collect()
}

#[test]
fn terms_split_whitespace_and_collapse_repeats_in_order() {
    assert_eq!(
        terms(" beta\talpha\nbeta  gamma ").unwrap().as_slice(),
        ["beta", "alpha", "gamma"]
    );
}

#[test]
fn terms_normalize_and_collapse_equivalent_terms() {
    assert_eq!(
        terms("ÉCOLE école ＦＯＯ").unwrap().as_slice(),
        ["école", "foo"]
    );
}

#[test]
fn terms_reject_empty_or_whitespace_keywords() {
    for keyword in ["", " \t\n", "\u{2003}", "\u{3000}"] {
        assert_eq!(
            terms(keyword),
            Err(UsageError::NoKeywordTerm {
                keyword: keyword.into()
            })
        );
    }
}

#[test]
fn score_gives_blocks_that_hold_every_term_as_substrings_in_block_order() {
    let blocks = ["alpha alone", "alphabet soup beta", "beta", "beta alpha"];
    let scored = scores(&terms("alpha beta").unwrap(), &blocks);
    assert_eq!(
        scored.iter().map(Option::is_some).collect::<Vec<_>>(),
        [false, true, false, true]
    );
}

#[test]
fn score_counts_non_overlapping_occurrences_with_corpus_lengths() {
    let blocks = ["aaaa", "a", "zzzzzz"];
    let scored = scores(&terms("aa").unwrap(), &blocks);
    let n = 3.0_f64;
    let df = 1.0;
    let tf = 2.0;
    let length = 4.0;
    let avgdl = (4.0 + 1.0 + 6.0) / n;
    let k1 = 1.2;
    let b = 0.75;
    let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
    let expected = idf * tf * (k1 + 1.0) / (tf + k1 * (1.0 - b + b * length / avgdl));
    assert_eq!(scored.iter().flatten().count(), 1);
    assert!((scored[0].unwrap() - expected).abs() < 1e-9);
}

#[test]
fn score_sums_two_term_scores_using_all_blocks_for_document_frequency() {
    let blocks = ["cat cat dog", "cat", "dog dog", "neither"];
    let scored = scores(&terms("cat dog").unwrap(), &blocks);
    let n = 4.0_f64;
    let cat_df = 2.0;
    let dog_df = 2.0;
    let cat_tf = 2.0;
    let dog_tf = 1.0;
    let length = 11.0;
    let avgdl = (11.0 + 3.0 + 7.0 + 7.0) / n;
    let k1 = 1.2;
    let b = 0.75;
    let cat_idf = (1.0 + (n - cat_df + 0.5) / (cat_df + 0.5)).ln();
    let dog_idf = (1.0 + (n - dog_df + 0.5) / (dog_df + 0.5)).ln();
    let norm = k1 * (1.0 - b + b * length / avgdl);
    let cat_score = cat_idf * cat_tf * (k1 + 1.0) / (cat_tf + norm);
    let dog_score = dog_idf * dog_tf * (k1 + 1.0) / (dog_tf + norm);
    assert_eq!(scored.iter().flatten().count(), 1);
    assert!((scored[0].unwrap() - (cat_score + dog_score)).abs() < 1e-9);
}

#[test]
fn score_is_none_for_no_matches() {
    assert!(scores(&terms("cat").unwrap(), &["dog"])[0].is_none());
    assert!(scores(&terms("cat").unwrap(), &[]).is_empty());
}

#[test]
fn block_with_every_term_holds_every_term() {
    assert!(
        Matcher::new(&terms("alpha beta").unwrap())
            .count_block("alpha beta")
            .holds_every_term()
    );
}

#[test]
fn block_with_only_some_terms_does_not_hold_every_term() {
    assert!(
        !Matcher::new(&terms("alpha beta").unwrap())
            .count_block("alpha")
            .holds_every_term()
    );
}

#[test]
fn term_inside_a_longer_word_counts() {
    let cat = terms("cat").unwrap();
    let matcher = Matcher::new(&cat);
    assert!(matcher.count_block("scatter").holds_every_term());
    assert!(!matcher.count_block("dog").holds_every_term());
}

#[test]
fn first_match_is_the_character_position_of_the_earliest_term() {
    let terms = terms("second first").unwrap();
    assert_eq!(
        first_match(&Matcher::new(&terms), "ab first cd second"),
        Some(3)
    );
}

#[test]
fn first_match_is_none_when_no_term_occurs() {
    assert_eq!(
        first_match(&Matcher::new(&terms("missing").unwrap()), "some text"),
        None
    );
}

#[test]
fn first_match_found_only_after_normalization_points_at_the_original_character() {
    let text = format!("{}ＨＡＲＢＯＲ", "x".repeat(100));
    assert_eq!(
        first_match(&Matcher::new(&terms("harbor").unwrap()), &text),
        Some(100)
    );
}

#[test]
fn first_match_is_not_shifted_by_characters_that_expand_when_normalized() {
    let text = format!("{}term", "ﬃ".repeat(100));
    assert_eq!(
        first_match(&Matcher::new(&terms("term").unwrap()), &text),
        Some(100)
    );
}

#[test]
fn first_match_inside_an_expanded_lowercase_maps_to_the_original_character() {
    let text = format!("{}İ!", "x".repeat(80));
    assert_eq!(
        first_match(&Matcher::new(&terms("\u{0307}").unwrap()), &text),
        Some(80)
    );
}

#[test]
fn first_match_across_a_base_letter_and_a_combining_mark_is_found() {
    let text = format!("{}cafe\u{301}!", "x".repeat(100));
    assert_eq!(
        first_match(&Matcher::new(&terms("café").unwrap()), &text),
        Some(100)
    );
}

#[test]
fn block_numbers_give_length_and_non_overlapping_counts_in_term_order() {
    let block = Matcher::new(&terms("beta aa").unwrap()).count_block("aaaa beta");
    assert_eq!(block.length, 9);
    assert_eq!(block.counts, [1, 2]);
}

#[test]
fn block_holds_every_term_only_when_each_term_occurs() {
    let both = terms("alpha beta").unwrap();
    let matcher = Matcher::new(&both);
    assert!(matcher.count_block("alpha beta").holds_every_term());
    assert!(matcher.count_block("alphabetabeta").holds_every_term());
    assert!(!matcher.count_block("alpha").holds_every_term());
    assert!(!matcher.count_block("").holds_every_term());
}

fn reference_rank(terms: &Terms, normalized: &[&str]) -> Vec<(usize, f64)> {
    let n = normalized.len() as f64;
    let avgdl = normalized.iter().map(|text| text.len() as f64).sum::<f64>() / n;
    let mut scores = vec![0.0; normalized.len()];
    let mut matched = vec![0usize; normalized.len()];
    for term in terms.as_slice() {
        let counts: Vec<_> = normalized
            .iter()
            .map(|text| text.matches(term.as_str()).count())
            .collect();
        let df = counts.iter().filter(|&&count| count > 0).count() as f64;
        let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
        for (((score, matches), text), count) in scores
            .iter_mut()
            .zip(&mut matched)
            .zip(normalized)
            .zip(counts)
        {
            if count > 0 {
                *matches += 1;
                let tf = count as f64;
                let length_ratio = text.len() as f64 / avgdl;
                *score += idf * tf * 2.2 / (tf + 1.2 * (0.25 + 0.75 * length_ratio));
            }
        }
    }
    scores
        .into_iter()
        .zip(matched)
        .enumerate()
        .filter(|(_, (_, count))| *count == terms.as_slice().len())
        .map(|(index, (score, _))| (index, score))
        .collect()
}

const CORPUS: [&str; 9] = [
    "the cat sat on the mat with another cat",
    "dog days and cat naps",
    "",
    "catalog of dogs and dogfood, dog dog dog",
    "école des chats",
    "neither one nor the other, just a long filler block of text to vary the length",
    "cat",
    "dog",
    "cat dog bird fish cat dog bird fish cat dog",
];

#[test]
fn scores_equal_the_reference_formula_bit_for_bit() {
    for keyword in ["cat", "dog cat", "cat dog bird", "école", "the", "zzz", "a"] {
        let terms = terms(keyword).unwrap();
        let expected = reference_rank(&terms, &CORPUS);
        let actual: Vec<_> = scores(&terms, &CORPUS)
            .into_iter()
            .enumerate()
            .filter_map(|(index, score)| score.map(|score| (index, score)))
            .collect();
        assert_eq!(
            actual.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            expected.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            "{keyword}"
        );
        for ((_, actual), (_, expected)) in actual.iter().zip(&expected) {
            assert_eq!(actual.to_bits(), expected.to_bits(), "{keyword}");
        }
    }
}

#[test]
fn merged_partial_statistics_score_like_one_pass() {
    let terms = terms("cat dog").unwrap();
    let matcher = Matcher::new(&terms);
    let counted: Vec<_> = CORPUS
        .iter()
        .map(|text| matcher.count_block(text))
        .collect();
    let mut whole = Stats::new(&terms);
    counted.iter().for_each(|block| whole.add(block));
    let whole_scorer = whole.scorer();
    for split in 0..=counted.len() {
        let (head, tail) = counted.split_at(split);
        let mut merged = Stats::new(&terms);
        let mut first = Stats::new(&terms);
        head.iter().for_each(|block| first.add(block));
        let mut second = Stats::new(&terms);
        tail.iter().for_each(|block| second.add(block));
        merged.merge(second);
        merged.merge(first);
        assert_eq!(merged, whole);
        let merged_scorer = merged.scorer();
        for block in &counted {
            assert_eq!(
                merged_scorer.score(block).map(f64::to_bits),
                whole_scorer.score(block).map(f64::to_bits)
            );
        }
    }
}

#[test]
fn the_order_of_adds_does_not_change_scores() {
    let terms = terms("cat dog").unwrap();
    let matcher = Matcher::new(&terms);
    let counted: Vec<_> = CORPUS
        .iter()
        .map(|text| matcher.count_block(text))
        .collect();
    let mut forward = Stats::new(&terms);
    counted.iter().for_each(|block| forward.add(block));
    let mut backward = Stats::new(&terms);
    counted.iter().rev().for_each(|block| backward.add(block));
    let forward = forward.scorer();
    let backward = backward.scorer();
    for block in &counted {
        assert_eq!(
            forward.score(block).map(f64::to_bits),
            backward.score(block).map(f64::to_bits)
        );
    }
}

#[test]
fn a_block_missing_a_term_gets_no_score_but_counts_toward_the_terms_it_holds() {
    let terms = terms("cat dog").unwrap();
    let matcher = Matcher::new(&terms);
    let full = matcher.count_block("cat dog");
    let cat_only = matcher.count_block("cat");
    let mut with_partial = Stats::new(&terms);
    with_partial.add(&full);
    with_partial.add(&cat_only);
    let with_partial = with_partial.scorer();
    assert_eq!(with_partial.score(&cat_only), None);

    let n = 2.0_f64;
    let avgdl = (7.0 + 3.0) / n;
    let cat_idf = (1.0 + (n - 2.0 + 0.5) / (2.0 + 0.5)).ln();
    let dog_idf = (1.0 + (n - 1.0 + 0.5) / (1.0 + 0.5)).ln();
    let norm = 1.2 * (0.25 + 0.75 * (7.0 / avgdl));
    let expected = cat_idf * 2.2 / (1.0 + norm) + dog_idf * 2.2 / (1.0 + norm);
    assert_eq!(with_partial.score(&full), Some(expected));
}
