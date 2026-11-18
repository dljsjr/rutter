use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;
use serde::Serialize;

use crate::block::Kind;
use crate::harness::{Harness, Row};
use crate::scope::SessionFile;
use crate::time::TimeRange;
use crate::{format, normalize, output, rank, scope};

#[derive(Serialize)]
struct Report<'a> {
    hits: Vec<output::Hit>,
    total: usize,
    searched: &'a [Kind],
    not_searched: Vec<output::NotSearched>,
    scope: output::ScopeLine,
}

fn render_text(report: &Report) -> String {
    let mut rendered = output::render(
        &report.hits,
        report.total,
        report.searched,
        &report.not_searched,
    );
    rendered.push_str(&output::scope_line(&report.scope));
    rendered
}

struct Candidate {
    file_index: usize,
    entry_id: String,
    timestamp: String,
    kind: Kind,
    ordinal: u32,
    counts: rank::BlockCounts,
}

struct Scan {
    stats: rank::Stats,
    not_searched: [usize; Kind::ALL.len()],
    candidates: Vec<Candidate>,
}

impl Scan {
    fn new(terms: &rank::Terms) -> Self {
        Self {
            stats: rank::Stats::new(terms),
            not_searched: [0; Kind::ALL.len()],
            candidates: Vec::new(),
        }
    }

    fn merge(&mut self, mut other: Self) {
        self.stats.merge(other.stats);
        for (count, other) in self.not_searched.iter_mut().zip(other.not_searched) {
            *count += other;
        }
        self.candidates.append(&mut other.candidates);
    }
}

fn scan(
    harness: Harness,
    files: &[SessionFile],
    terms: &rank::Terms,
    matcher: &rank::Matcher<'_>,
    searched: &[Kind],
    range: &TimeRange,
) -> anyhow::Result<Scan> {
    files
        .par_iter()
        .enumerate()
        .try_fold(
            || Scan::new(terms),
            |mut scan, (file_index, file)| {
                harness.read(&file.path, |row| {
                    let Row::Block(block) = row else { return };
                    if !range.contains(block.timestamp) {
                        return;
                    }
                    let normalized = normalize::normalize(block.text);
                    if searched.contains(&block.kind) {
                        let counts = matcher.count_block(&normalized);
                        scan.stats.add(&counts);
                        if counts.holds_every_term() {
                            scan.candidates.push(Candidate {
                                file_index,
                                entry_id: block.entry_id.to_owned(),
                                timestamp: block.timestamp.to_owned(),
                                kind: block.kind,
                                ordinal: block.ordinal,
                                counts,
                            });
                        }
                    } else if matcher.holds_every_term(&normalized) {
                        scan.not_searched[block.kind as usize] += 1;
                    }
                })?;
                Ok(scan)
            },
        )
        .try_reduce(
            || Scan::new(terms),
            |mut scan, other| {
                scan.merge(other);
                Ok(scan)
            },
        )
}

fn read_hits(
    harness: Harness,
    files: &[SessionFile],
    matcher: &rank::Matcher<'_>,
    matches: &[(f64, Candidate)],
) -> anyhow::Result<Vec<output::Hit>> {
    let mut by_file = BTreeMap::<_, HashMap<_, _>>::new();
    for (index, (score, candidate)) in matches.iter().enumerate() {
        by_file.entry(candidate.file_index).or_default().insert(
            (candidate.entry_id.as_str(), candidate.ordinal),
            (index, *score, candidate),
        );
    }
    let file_hits: Vec<_> = by_file
        .into_par_iter()
        .map(|(file_index, wanted)| -> anyhow::Result<_> {
            let file = &files[file_index];
            let mut hits = Vec::new();
            harness.read(&file.path, |row| {
                if let Row::Block(block) = row
                    && let Some(&(index, score, candidate)) =
                        wanted.get(&(block.entry_id, block.ordinal))
                {
                    let snippet =
                        output::snippet(block.text, rank::first_match(matcher, block.text));
                    let hit = output::Hit::new(
                        &file.session_id,
                        &candidate.entry_id,
                        &candidate.timestamp,
                        candidate.kind,
                        score,
                        snippet,
                    );
                    hits.push((index, hit));
                }
            })?;
            Ok(hits)
        })
        .collect();
    let mut hits: Vec<_> = (0..matches.len()).map(|_| None).collect();
    for group in file_hits {
        for (index, hit) in group? {
            hits[index] = Some(hit);
        }
    }
    // A file can vanish between the scan and the snippet read.
    Ok(hits.into_iter().flatten().collect())
}

pub fn search(
    source: &scope::Source,
    terms: &rank::Terms,
    searched: &[Kind],
    limit: usize,
    scope: &scope::Scope,
    range: &TimeRange,
    format: format::Format,
) -> anyhow::Result<String> {
    let files = if scope.needs_nested() {
        scope::discover_nested(source)?
    } else {
        scope::discover(source)?
    };
    let selection = scope::select(files, scope)?;
    let files = &selection.files;
    let matcher = rank::Matcher::new(terms);
    let scan = scan(source.harness, files, terms, &matcher, searched, range)?;
    let scorer = scan.stats.scorer();
    let not_searched = Kind::ALL
        .into_iter()
        .filter(|kind| !searched.contains(kind))
        .map(|kind| output::NotSearched {
            kind,
            count: scan.not_searched[kind as usize],
        })
        .collect();
    let mut matches: Vec<_> = scan
        .candidates
        .into_iter()
        .filter_map(|block| Some((scorer.score(&block.counts)?, block)))
        .collect();
    matches.sort_unstable_by(|(score_a, a), (score_b, b)| {
        score_b
            .total_cmp(score_a)
            .then_with(|| b.timestamp.cmp(&a.timestamp))
            .then_with(|| {
                files[a.file_index]
                    .session_id
                    .cmp(&files[b.file_index].session_id)
            })
            .then_with(|| a.entry_id.cmp(&b.entry_id))
            .then_with(|| a.file_index.cmp(&b.file_index))
            .then_with(|| a.ordinal.cmp(&b.ordinal))
    });
    let total = matches.len();
    matches.truncate(limit);
    let hits = read_hits(source.harness, files, &matcher, &matches)?;
    let report = Report {
        hits,
        total,
        searched,
        not_searched,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, &report, render_text)
}
