use rutter::normalize::{normalize, normalize_all};

#[test]
fn normalize_lowercases_ascii() {
    assert_eq!(normalize("HELLO"), "hello");
}

#[test]
fn normalize_lowercases_non_ascii() {
    assert_eq!(normalize("ÉCOLE"), "école");
}

#[test]
fn normalize_folds_full_width_letters() {
    assert_eq!(normalize("ＦＵＬＬＷＩＤＴＨ"), "fullwidth");
}

#[test]
fn normalize_folds_compatibility_ligatures() {
    assert_eq!(normalize("ﬁ"), "fi");
}

#[test]
fn normalize_preserves_normalized_text_and_empty_string() {
    assert_eq!(normalize("already é"), "already é");
    assert_eq!(normalize(""), "");
}

#[test]
fn normalize_all_preserves_order_and_matches_normalize() {
    let texts = ["HELLO", "ÉCOLE", "ﬁ", "ＦＯＯ", ""];
    let expected: Vec<_> = texts.iter().map(|text| normalize(text)).collect();
    assert_eq!(normalize_all(&texts), expected);
}

#[test]
fn normalize_folds_compatibility_capitals_to_lowercase() {
    assert_eq!(normalize("𝐇𝐚𝐫𝐛𝐨𝐫"), "harbor");
    assert_eq!(normalize("ＨＡＲＢＯＲ"), "harbor");
    assert_eq!(normalize("ℝust"), "rust");
}
