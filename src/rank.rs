use std::collections::HashSet;

use memchr::memmem::Finder;

use crate::normalize::normalize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms(Vec<String>);

impl Terms {
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

pub fn terms(keyword: &str) -> Result<Terms, &'static str> {
    let normalized = normalize(keyword);
    let mut seen = HashSet::new();
    let terms: Vec<_> = normalized
        .split_whitespace()
        .filter(|term| seen.insert(*term))
        .map(str::to_owned)
        .collect();
    if terms.is_empty() {
        Err("keyword must contain a term")
    } else {
        Ok(Terms(terms))
    }
}

pub fn count_matches(terms: &Terms, normalized: &[&str]) -> usize {
    let finders: Vec<_> = terms.as_slice().iter().map(Finder::new).collect();
    normalized
        .iter()
        .filter(|text| {
            finders
                .iter()
                .all(|finder| finder.find(text.as_bytes()).is_some())
        })
        .count()
}

pub fn first_match(terms: &Terms, text: &str) -> Option<usize> {
    let normalized = normalize(text);
    let first = terms
        .as_slice()
        .iter()
        .filter_map(|term| Finder::new(term).find(normalized.as_bytes()))
        .min()?;
    if text.is_ascii() {
        return Some(first);
    }
    let ends: Vec<usize> = text
        .char_indices()
        .map(|(index, c)| index + c.len_utf8())
        .collect();
    let covers = |chars: usize| {
        chars
            .checked_sub(1)
            .and_then(|last| ends.get(last))
            .and_then(|end| text.get(..*end))
            .is_some_and(|prefix| normalize(prefix).len() > first)
    };
    let (mut low, mut high) = (1, ends.len());
    while low < high {
        let middle = low + (high - low) / 2;
        if covers(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    Some(low.saturating_sub(1))
}

pub struct Match {
    pub index: usize,
    pub score: f64,
}

pub fn rank(terms: &Terms, normalized: &[&str]) -> Vec<Match> {
    let n = normalized.len() as f64;
    let avgdl = normalized.iter().map(|text| text.len() as f64).sum::<f64>() / n;
    let mut scores = vec![0.0; normalized.len()];
    let mut matched = vec![0usize; normalized.len()];
    for term in terms.as_slice() {
        let finder = Finder::new(term);
        let counts: Vec<_> = normalized
            .iter()
            .map(|text| finder.find_iter(text.as_bytes()).count())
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
        .map(|(index, (score, _))| Match { index, score })
        .collect()
}
