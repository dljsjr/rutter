use crate::{block::Kind, extract, format, normalize, output, rank, scope};
use serde::Serialize;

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

pub fn search(
    source: &scope::Source,
    terms: &rank::Terms,
    searched: &[crate::block::Kind],
    limit: usize,
    scope: &scope::Scope,
    range: &crate::time::TimeRange,
    format: crate::format::Format,
) -> anyhow::Result<String> {
    let files = if scope.needs_nested() {
        scope::discover_nested(source)?
    } else {
        scope::discover(source)?
    };
    let selection = scope::select(files, scope)?;
    let blocks = extract::text_blocks(source.harness, &selection.files, range)?;
    let texts: Vec<_> = blocks.iter().map(|block| block.text.as_str()).collect();
    let normalized = normalize::normalize_all(&texts);
    let mut stats = rank::Stats::new(terms);
    let candidates: Vec<_> = blocks
        .iter()
        .zip(&normalized)
        .filter(|(block, _)| searched.contains(&block.kind))
        .map(|(block, text)| {
            let counts = rank::count_block(terms, text);
            stats.add(&counts);
            (block, counts)
        })
        .collect();
    let not_searched: Vec<_> = Kind::ALL
        .into_iter()
        .filter(|kind| !searched.contains(kind))
        .map(|kind| {
            let count = blocks
                .iter()
                .zip(&normalized)
                .filter(|(block, text)| {
                    block.kind == kind && rank::count_block(terms, text).holds_every_term()
                })
                .count();
            output::NotSearched { kind, count }
        })
        .collect();
    let mut matches: Vec<_> = candidates
        .into_iter()
        .filter_map(|(block, counts)| Some((stats.score(&counts)?, block)))
        .collect();
    matches.sort_by(|(score_a, block_a), (score_b, block_b)| {
        score_b
            .total_cmp(score_a)
            .then_with(|| block_b.timestamp.cmp(&block_a.timestamp))
            .then_with(|| block_a.session_id.cmp(&block_b.session_id))
            .then_with(|| block_a.entry_id.cmp(&block_b.entry_id))
    });
    let total = matches.len();
    let hits = matches
        .into_iter()
        .take(limit)
        .map(|(score, block)| {
            let snippet = output::snippet(&block.text, rank::first_match(terms, &block.text));
            output::Hit::new(block, score, snippet)
        })
        .collect();
    let report = Report {
        hits,
        total,
        searched,
        not_searched,
        scope: output::selection_scope(source.harness, &selection, scope, range),
    };
    format::render(format, &report, render_text)
}
