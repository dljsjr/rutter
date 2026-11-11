use rutter::rank::{rank, terms};

#[test]
fn terms_split_whitespace_and_collapse_repeats_in_order() {
    assert_eq!(
        terms(" beta\talpha\nbeta  gamma "),
        ["beta", "alpha", "gamma"]
    );
}

#[test]
fn terms_normalize_and_collapse_equivalent_terms() {
    assert_eq!(terms("ÉCOLE école ＦＯＯ"), ["école", "foo"]);
}

#[test]
fn terms_return_empty_for_empty_or_whitespace_keyword() {
    assert!(terms("").is_empty());
    assert!(terms(" \t\n").is_empty());
}

#[test]
fn rank_matches_every_term_as_substrings_in_index_order() {
    let blocks = ["alpha alone", "alphabet soup beta", "beta", "beta alpha"].map(String::from);
    let matches = rank(&terms("alpha beta"), &blocks);
    assert_eq!(matches.iter().map(|m| m.index).collect::<Vec<_>>(), [1, 3]);
}

#[test]
fn rank_scores_non_overlapping_occurrences_with_corpus_lengths() {
    let blocks = ["aaaa", "a", "zzzzzz"].map(String::from);
    let hits = rank(&terms("aa"), &blocks);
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
    let blocks = ["cat cat dog", "cat", "dog dog", "neither"].map(String::from);
    let hits = rank(&terms("cat dog"), &blocks);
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
fn rank_returns_empty_for_no_blocks_no_matches_or_no_terms() {
    assert!(rank(&terms("cat"), &[]).is_empty());
    assert!(rank(&terms("cat"), &["dog".into()]).is_empty());
    assert!(rank(&[], &["cat".into()]).is_empty());
}

#[test]
fn count_block_with_every_term() {
    assert_eq!(
        rutter::rank::count_matches(&terms("alpha beta"), &["alpha beta".into()]),
        1
    );
}

#[test]
fn count_rejects_block_with_only_some_terms() {
    assert_eq!(
        rutter::rank::count_matches(&terms("alpha beta"), &["alpha".into()]),
        0
    );
}

#[test]
fn count_term_inside_longer_word() {
    assert_eq!(
        rutter::rank::count_matches(&terms("cat"), &["scatter".into()]),
        1
    );
}

#[test]
fn count_several_matching_blocks() {
    assert_eq!(
        rutter::rank::count_matches(&terms("cat"), &["cat".into(), "dog".into(), "cats".into()]),
        2
    );
}

#[test]
fn count_no_blocks_is_zero() {
    assert_eq!(rutter::rank::count_matches(&terms("cat"), &[]), 0);
}

#[test]
fn count_no_terms_is_zero() {
    assert_eq!(rutter::rank::count_matches(&[], &["cat".into()]), 0);
}
