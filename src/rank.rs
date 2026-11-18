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

pub struct BlockCounts {
    pub length: usize,
    pub counts: Vec<usize>,
}

impl BlockCounts {
    pub fn holds_every_term(&self) -> bool {
        self.counts.iter().all(|&count| count > 0)
    }
}

pub fn count_block(terms: &Terms, text: &str) -> BlockCounts {
    BlockCounts {
        length: text.len(),
        counts: terms
            .as_slice()
            .iter()
            .map(|term| Finder::new(term).find_iter(text.as_bytes()).count())
            .collect(),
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

    pub fn score(&self, block: &BlockCounts) -> Option<f64> {
        if !block.holds_every_term() {
            return None;
        }
        let n = self.blocks as f64;
        let avgdl = self.length as f64 / n;
        let mut score = 0.0;
        for (&documents, &count) in self.document_counts.iter().zip(&block.counts) {
            let df = documents as f64;
            let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
            let tf = count as f64;
            let length_ratio = block.length as f64 / avgdl;
            score += idf * tf * 2.2 / (tf + 1.2 * (0.25 + 0.75 * length_ratio));
        }
        Some(score)
    }
}
