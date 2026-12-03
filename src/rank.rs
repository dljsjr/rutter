use std::collections::HashSet;

use memchr::memmem::Finder;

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
}

impl<'a> Matcher<'a> {
    pub fn new(terms: &'a Terms) -> Self {
        Self {
            finders: terms.as_slice().iter().map(Finder::new).collect(),
        }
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
        .filter_map(|finder| finder.find(normalized.as_bytes()))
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
        Stats {
            blocks: 0,
            length: 0,
            document_counts: vec![0; terms.as_slice().len()],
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
        if !block.holds_every_term() {
            return None;
        }
        let length_ratio = block.length as f64 / self.avgdl;
        let norm = 1.2 * (0.25 + 0.75 * length_ratio);
        let mut score = 0.0;
        for (&idf, &count) in self.idf.iter().zip(&block.counts) {
            let tf = count as f64;
            score += idf * tf * 2.2 / (tf + norm);
        }
        Some(score)
    }
}
