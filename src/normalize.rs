use icu_normalizer::ComposingNormalizer;
use rayon::prelude::*;

pub fn normalize(text: &str) -> String {
    ComposingNormalizer::new_nfkc()
        .normalize(&text.to_lowercase())
        .into_owned()
}

pub fn normalize_all(texts: &[&str]) -> Vec<String> {
    texts.par_iter().map(|text| normalize(text)).collect()
}
