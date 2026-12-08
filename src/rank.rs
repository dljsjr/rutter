use std::collections::HashSet;

use memchr::memmem::Finder;

use crate::boolean::{BooleanAtom, BooleanQuery};
use crate::error::UsageError;
use crate::normalize::normalize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms(Vec<String>);

impl Terms {
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

pub fn terms(keyword: &str) -> Result<Terms, UsageError> {
    let normalized = normalize(keyword);
    let mut seen = HashSet::new();
    let terms: Vec<_> = normalized
        .split_whitespace()
        .filter(|term| seen.insert(*term))
        .map(str::to_owned)
        .collect();
    if terms.is_empty() {
        Err(UsageError::NoKeywordTerm {
            keyword: keyword.to_owned(),
        })
    } else {
        Ok(Terms(terms))
    }
}

pub struct Matcher<'a> {
    finders: Vec<Finder<'a>>,
    boolean: Option<&'a BooleanQuery>,
}

impl<'a> Matcher<'a> {
    pub fn new(terms: &'a Terms) -> Self {
        Self {
            finders: terms.as_slice().iter().map(Finder::new).collect(),
            boolean: None,
        }
    }

    pub(crate) fn boolean(query: &'a BooleanQuery) -> Self {
        Self {
            finders: query
                .atoms()
                .iter()
                .map(|atom| Finder::new(atom.text()))
                .collect(),
            boolean: Some(query),
        }
    }

    pub(crate) fn stats(&self) -> Stats {
        Stats::with_term_count(self.finders.len())
    }

    pub(crate) fn matches_block(&self, counts: &BlockCounts) -> bool {
        match self.boolean {
            Some(query) => {
                query.matches(|index| counts.counts.get(index).is_some_and(|&count| count > 0))
            }
            None => counts.holds_every_term(),
        }
    }

    pub(crate) fn matches_text(&self, normalized: &str) -> bool {
        match self.boolean {
            Some(query) => query.matches(|index| {
                self.finders
                    .get(index)
                    .is_some_and(|finder| finder.find(normalized.as_bytes()).is_some())
            }),
            None => self.holds_every_term(normalized),
        }
    }

    fn is_positive(&self, index: usize) -> bool {
        self.boolean.is_none_or(|query| {
            query
                .atoms()
                .get(index)
                .is_some_and(BooleanAtom::is_positive)
        })
    }

    pub(crate) fn score_matched(&self, scorer: &Scorer, counts: &BlockCounts) -> f64 {
        scorer.score_present(counts, |index| self.is_positive(index))
    }

    pub fn count_block(&self, normalized: &str) -> BlockCounts {
        BlockCounts {
            length: normalized.len(),
            counts: self
                .finders
                .iter()
                .map(|finder| finder.find_iter(normalized.as_bytes()).count())
                .collect(),
        }
    }

    pub fn holds_every_term(&self, normalized: &str) -> bool {
        self.finders
            .iter()
            .all(|finder| finder.find(normalized.as_bytes()).is_some())
    }
}

pub fn first_match(matcher: &Matcher<'_>, text: &str) -> Option<usize> {
    let normalized = normalize(text);
    let first = matcher
        .finders
        .iter()
        .enumerate()
        .filter(|(index, _)| matcher.is_positive(*index))
        .filter_map(|(_, finder)| finder.find(normalized.as_bytes()))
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

pub struct BlockCounts {
    pub length: usize,
    pub counts: Vec<usize>,
}

impl BlockCounts {
    pub fn holds_every_term(&self) -> bool {
        self.counts.iter().all(|&count| count > 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    blocks: usize,
    length: usize,
    document_counts: Vec<usize>,
}

impl Stats {
    pub fn new(terms: &Terms) -> Self {
        Self::with_term_count(terms.as_slice().len())
    }

    fn with_term_count(term_count: usize) -> Self {
        Self {
            blocks: 0,
            length: 0,
            document_counts: vec![0; term_count],
        }
    }

    pub fn add(&mut self, block: &BlockCounts) {
        self.blocks += 1;
        self.length += block.length;
        for (documents, &count) in self.document_counts.iter_mut().zip(&block.counts) {
            if count > 0 {
                *documents += 1;
            }
        }
    }

    pub fn merge(&mut self, other: Stats) {
        self.blocks += other.blocks;
        self.length += other.length;
        for (documents, other) in self.document_counts.iter_mut().zip(other.document_counts) {
            *documents += other;
        }
    }

    pub fn scorer(&self) -> Scorer {
        let n = self.blocks as f64;
        Scorer {
            avgdl: self.length as f64 / n,
            idf: self
                .document_counts
                .iter()
                .map(|&documents| {
                    let df = documents as f64;
                    (1.0 + (n - df + 0.5) / (df + 0.5)).ln()
                })
                .collect(),
        }
    }
}

pub struct Scorer {
    avgdl: f64,
    idf: Vec<f64>,
}

impl Scorer {
    pub fn score(&self, block: &BlockCounts) -> Option<f64> {
        block
            .holds_every_term()
            .then(|| self.score_present(block, |_| true))
    }

    fn score_present(&self, block: &BlockCounts, is_positive: impl Fn(usize) -> bool) -> f64 {
        let length_ratio = block.length as f64 / self.avgdl;
        let norm = 1.2 * (0.25 + 0.75 * length_ratio);
        let mut score = 0.0;
        for (index, (&idf, &count)) in self.idf.iter().zip(&block.counts).enumerate() {
            if count > 0 && is_positive(index) {
                let tf = count as f64;
                score += idf * tf * 2.2 / (tf + norm);
            }
        }
        score
    }
}
