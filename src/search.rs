use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use rayon::prelude::*;
use serde::Serialize;

use crate::block::Kind;
use crate::error::Error;
use crate::harness::{Block, Harness, Row};
use crate::query::{self, Query};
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
    #[serde(skip)]
    result_kind: output::ResultKind,
}

fn render_text(report: &Report) -> String {
    let mut rendered = output::render_results(
        &report.hits,
        report.total,
        report.searched,
        &report.not_searched,
        report.result_kind,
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
}

impl Candidate {
    fn new(file_index: usize, block: &Block<'_>) -> Self {
        Self {
            file_index,
            entry_id: block.entry_id.to_owned(),
            timestamp: block.timestamp.to_owned(),
            kind: block.kind,
            ordinal: block.ordinal,
        }
    }
}

type KindCounts = [usize; Kind::ALL.len()];

struct Kinds<'a> {
    searched: &'a [Kind],
    unsearched: Vec<Kind>,
}

impl<'a> Kinds<'a> {
    fn new(searched: &'a [Kind]) -> Self {
        // Unsearched matches show that an empty result can hide a conversation,
        // which a search of opt-in kinds alone does not ask about.
        let unsearched = if searched.iter().all(|kind| kind.is_opt_in()) {
            Vec::new()
        } else {
            Kind::ALL
                .into_iter()
                .filter(|kind| !searched.contains(kind))
                .collect()
        };
        Self {
            searched,
            unsearched,
        }
    }

    /// Whether a block of this kind is searched, counted as not searched, or neither.
    fn searched(&self, kind: Kind) -> Option<bool> {
        if self.searched.contains(&kind) {
            Some(true)
        } else {
            self.unsearched.contains(&kind).then_some(false)
        }
    }
}
type Match = (Option<f64>, Candidate);

fn compare(files: &[SessionFile], (score_a, a): &Match, (score_b, b): &Match) -> Ordering {
    score_a
        .zip(*score_b)
        .map_or(Ordering::Equal, |(a, b)| b.total_cmp(&a))
        .then_with(|| b.timestamp.cmp(&a.timestamp))
        .then_with(|| {
            files[a.file_index]
                .session_id
                .cmp(&files[b.file_index].session_id)
        })
        .then_with(|| a.entry_id.cmp(&b.entry_id))
        .then_with(|| a.file_index.cmp(&b.file_index))
        .then_with(|| a.ordinal.cmp(&b.ordinal))
}

#[derive(Default)]
struct TopScores {
    results: Vec<Match>,
    total: usize,
}

impl TopScores {
    fn keep(&mut self, files: &[SessionFile], limit: usize, result: Match) {
        let index = self
            .results
            .partition_point(|other| compare(files, other, &result).is_le());
        if index < limit {
            if self.results.len() == limit {
                self.results.pop();
            }
            self.results.insert(index, result);
        }
    }
}

struct Scan<S, C> {
    stats: S,
    not_searched: KindCounts,
    candidates: Vec<(Candidate, C)>,
}

impl<S, C> Scan<S, C> {
    fn keep(&mut self, file_index: usize, block: &Block<'_>, counts: C) {
        self.candidates
            .push((Candidate::new(file_index, block), counts));
    }
}

fn scan<S: Send, C: Send>(
    harness: Harness,
    files: &[SessionFile],
    kinds: &Kinds<'_>,
    range: &TimeRange,
    new_stats: impl Fn() -> S + Sync,
    merge_stats: impl Fn(&mut S, S) + Sync,
    visit: impl Fn(&mut Scan<S, C>, usize, &Block<'_>, bool) + Sync,
) -> Result<Scan<S, C>, Error> {
    let empty = || Scan {
        stats: new_stats(),
        not_searched: [0; Kind::ALL.len()],
        candidates: Vec::new(),
    };
    files
        .par_iter()
        .enumerate()
        .try_fold(empty, |mut scan, (file_index, file)| {
            harness.read(&file.path, |row| {
                let Row::Block(block) = row else { return };
                if !range.contains(block.timestamp) {
                    return;
                }
                let Some(searched) = kinds.searched(block.kind) else {
                    return;
                };
                visit(&mut scan, file_index, &block, searched);
            })?;
            Ok(scan)
        })
        .try_reduce(empty, |mut scan, mut other| {
            merge_stats(&mut scan.stats, other.stats);
            for (count, other) in scan.not_searched.iter_mut().zip(other.not_searched) {
                *count += other;
            }
            scan.candidates.append(&mut other.candidates);
            Ok(scan)
        })
}

enum Matcher<'a> {
    Ranked(rank::Matcher<'a>),
    Regex(&'a regex::Regex),
    Semantic(&'a (dyn Fn(&str) -> f64 + Sync)),
}

impl Matcher<'_> {
    fn scan(
        &self,
        harness: Harness,
        files: &[SessionFile],
        kinds: &Kinds<'_>,
        range: &TimeRange,
        limit: usize,
    ) -> Result<(Vec<Match>, KindCounts, usize), Error> {
        match self {
            Self::Ranked(matcher) => {
                let scan = scan(
                    harness,
                    files,
                    kinds,
                    range,
                    || matcher.stats(),
                    rank::Stats::merge,
                    |scan, file_index, block, searched| {
                        let normalized = normalize::normalize(block.text);
                        if searched {
                            let counts = matcher.count_block(&normalized);
                            scan.stats.add(&counts);
                            if matcher.matches_block(&counts) {
                                scan.keep(file_index, block, counts);
                            }
                        } else if matcher.matches_text(&normalized) {
                            scan.not_searched[block.kind as usize] += 1;
                        }
                    },
                )?;
                let scorer = scan.stats.scorer();
                let matches: Vec<_> = scan
                    .candidates
                    .into_iter()
                    .map(|(block, counts)| (Some(matcher.score_matched(&scorer, &counts)), block))
                    .collect();
                let total = matches.len();
                Ok((matches, scan.not_searched, total))
            }
            Self::Regex(regex) => {
                let scan = scan(
                    harness,
                    files,
                    kinds,
                    range,
                    || (),
                    |(), ()| (),
                    |scan, file_index, block, searched| {
                        if regex.find(block.text).is_some() {
                            if searched {
                                scan.keep(file_index, block, ());
                            } else {
                                scan.not_searched[block.kind as usize] += 1;
                            }
                        }
                    },
                )?;
                let matches: Vec<_> = scan
                    .candidates
                    .into_iter()
                    .map(|(block, ())| (None, block))
                    .collect();
                let total = matches.len();
                Ok((matches, scan.not_searched, total))
            }
            Self::Semantic(score) => {
                let scan = scan::<_, ()>(
                    harness,
                    files,
                    kinds,
                    range,
                    TopScores::default,
                    |top, other| {
                        top.total += other.total;
                        for result in other.results {
                            top.keep(files, limit, result);
                        }
                    },
                    |scan, file_index, block, _| {
                        scan.stats.total += 1;
                        let result = (Some(score(block.text)), Candidate::new(file_index, block));
                        scan.stats.keep(files, limit, result);
                    },
                )?;
                Ok((scan.stats.results, scan.not_searched, scan.stats.total))
            }
        }
    }

    fn first_match(&self, text: &str) -> Option<usize> {
        match self {
            Self::Ranked(matcher) => rank::first_match(matcher, text),
            Self::Regex(regex) => query::first_match(regex, text),
            Self::Semantic(_) => None,
        }
    }
}

fn read_hits(
    harness: Harness,
    files: &[SessionFile],
    matcher: &Matcher<'_>,
    matches: &[Match],
) -> Result<Vec<output::Hit>, Error> {
    let mut by_file = BTreeMap::<_, HashMap<_, _>>::new();
    for (index, (score, candidate)) in matches.iter().enumerate() {
        by_file.entry(candidate.file_index).or_default().insert(
            (candidate.entry_id.as_str(), candidate.ordinal),
            (index, *score, candidate),
        );
    }
    let file_hits: Vec<_> = by_file
        .into_par_iter()
        .map(|(file_index, wanted)| -> Result<_, Error> {
            let file = &files[file_index];
            let mut hits = Vec::new();
            harness.read(&file.path, |row| {
                if let Row::Block(block) = row
                    && let Some(&(index, score, candidate)) =
                        wanted.get(&(block.entry_id, block.ordinal))
                {
                    let snippet = output::snippet(block.text, matcher.first_match(block.text));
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

pub fn search_semantic(
    source: &scope::Source,
    score: &(dyn Fn(&str) -> f64 + Sync),
    searched: &[Kind],
    limit: usize,
    scope: &scope::Scope,
    range: &TimeRange,
    format: format::Format,
) -> Result<String, Error> {
    run(
        source,
        Matcher::Semantic(score),
        searched,
        limit,
        scope,
        range,
        format,
    )
}

pub fn search(
    source: &scope::Source,
    query: &Query,
    searched: &[Kind],
    limit: usize,
    scope: &scope::Scope,
    range: &TimeRange,
    format: format::Format,
) -> Result<String, Error> {
    let matcher = match query {
        Query::Keyword(terms) => Matcher::Ranked(rank::Matcher::new(terms)),
        Query::Boolean(query) => Matcher::Ranked(rank::Matcher::boolean(query)),
        Query::Regex(regex) => Matcher::Regex(regex),
    };
    run(source, matcher, searched, limit, scope, range, format)
}

fn run(
    source: &scope::Source,
    matcher: Matcher<'_>,
    searched: &[Kind],
    limit: usize,
    scope: &scope::Scope,
    range: &TimeRange,
    format: format::Format,
) -> Result<String, Error> {
    let files = if scope.needs_nested() {
        scope::discover_nested(source)?
    } else {
        scope::discover(source)?
    };
    let selection = scope::select(source.harness, files, scope)?;
    let files = &selection.files;
    let semantic = matches!(matcher, Matcher::Semantic(_));
    let kinds = if semantic {
        Kinds {
            searched,
            unsearched: Vec::new(),
        }
    } else {
        Kinds::new(searched)
    };
    let (mut matches, counts, total) = matcher.scan(source.harness, files, &kinds, range, limit)?;
    let not_searched = kinds
        .unsearched
        .into_iter()
        .map(|kind| output::NotSearched {
            kind,
            count: counts[kind as usize],
        })
        .collect();
    matches.sort_unstable_by(|a, b| compare(files, a, b));
    matches.truncate(limit);
    let hits = read_hits(source.harness, files, &matcher, &matches)?;
    let report = Report {
        hits,
        total,
        searched,
        not_searched,
        scope: output::selection_scope(source.harness, &selection, scope, range),
        result_kind: if semantic {
            output::ResultKind::ScoredCandidate
        } else {
            output::ResultKind::Match
        },
    };
    format::render(format, 1, &report, render_text)
}
