use rutter::rank::{rank, terms};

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
        assert_eq!(terms(keyword).unwrap_err(), "keyword must contain a term");
    }
}

#[test]
fn rank_matches_every_term_as_substrings_in_index_order() {
    let blocks = ["alpha alone", "alphabet soup beta", "beta", "beta alpha"];
    let matches = rank(&terms("alpha beta").unwrap(), &blocks);
    assert_eq!(matches.iter().map(|m| m.index).collect::<Vec<_>>(), [1, 3]);
}

#[test]
fn rank_scores_non_overlapping_occurrences_with_corpus_lengths() {
    let blocks = ["aaaa", "a", "zzzzzz"];
    let hits = rank(&terms("aa").unwrap(), &blocks);
    let n = 3.0_f64;
    let df = 1.0;
    let tf = 2.0;
    let length = 4.0;
    let avgdl = (4.0 + 1.0 + 6.0) / n;
    let k1 = 1.2;
    let b = 0.75;
    let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
    let expected = idf * tf * (k1 + 1.0) / (tf + k1 * (1.0 - b + b * length / avgdl));
    assert_eq!(hits.len(), 1);
    assert!((hits[0].score - expected).abs() < 1e-9);
}

#[test]
fn rank_sums_two_term_scores_using_all_blocks_for_document_frequency() {
    let blocks = ["cat cat dog", "cat", "dog dog", "neither"];
    let hits = rank(&terms("cat dog").unwrap(), &blocks);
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
    assert_eq!(hits.len(), 1);
    assert!((hits[0].score - (cat_score + dog_score)).abs() < 1e-9);
}

#[test]
fn rank_returns_empty_for_no_blocks_or_no_matches() {
    assert!(rank(&terms("cat").unwrap(), &[]).is_empty());
    assert!(rank(&terms("cat").unwrap(), &["dog"]).is_empty());
}

#[test]
fn count_block_with_every_term() {
    assert_eq!(
        rutter::rank::count_matches(&terms("alpha beta").unwrap(), &["alpha beta"]),
        1
    );
}

#[test]
fn count_rejects_block_with_only_some_terms() {
    assert_eq!(
        rutter::rank::count_matches(&terms("alpha beta").unwrap(), &["alpha"]),
        0
    );
}

#[test]
fn count_term_inside_longer_word() {
    assert_eq!(
        rutter::rank::count_matches(&terms("cat").unwrap(), &["scatter"]),
        1
    );
}

#[test]
fn count_several_matching_blocks() {
    assert_eq!(
        rutter::rank::count_matches(&terms("cat").unwrap(), &["cat", "dog", "cats"]),
        2
    );
}

#[test]
fn count_no_blocks_is_zero() {
    assert_eq!(rutter::rank::count_matches(&terms("cat").unwrap(), &[]), 0);
}
