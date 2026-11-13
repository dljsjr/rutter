use crate::{block::Kind, extract, format, normalize, output, rank, scope};
use serde::{Serialize, Serializer, ser::SerializeSeq};

#[derive(Serialize)]
struct Report<'a> {
    #[serde(serialize_with = "serialize_hits")]
    hits: Vec<output::Hit<'a>>,
    total: usize,
    searched: &'a [Kind],
    #[serde(serialize_with = "serialize_not_searched")]
    not_searched: Vec<(Kind, usize)>,
    scope: output::ScopeLine,
}

#[derive(Serialize)]
struct Hit<'a> {
    session_id: &'a str,
    entry_id: &'a str,
    timestamp: &'a str,
    kind: Kind,
    score: f64,
    snippet: &'a str,
}

#[derive(Serialize)]
struct NotSearched {
    kind: Kind,
    count: usize,
}

fn serialize_hits<S: Serializer>(hits: &[output::Hit], serializer: S) -> Result<S::Ok, S::Error> {
    let mut sequence = serializer.serialize_seq(Some(hits.len()))?;
    for hit in hits {
        let block = hit.block;
        sequence.serialize_element(&Hit {
            session_id: &block.session_id,
            entry_id: &block.entry_id,
            timestamp: &block.timestamp,
            kind: block.kind,
            score: format!("{:.2}", hit.score)
                .parse::<f64>()
                .map_err(serde::ser::Error::custom)?,
            snippet: &hit.snippet,
        })?;
    }
    sequence.end()
}

fn serialize_not_searched<S: Serializer>(
    not_searched: &[(Kind, usize)],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(
        not_searched
            .iter()
            .map(|&(kind, count)| NotSearched { kind, count }),
    )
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
    let (searched_blocks, searched_texts): (Vec<_>, Vec<_>) = blocks
        .iter()
        .zip(&normalized)
        .filter(|(block, _)| searched.contains(&block.kind))
        .map(|(block, text)| (block, text.as_str()))
        .unzip();
    let not_searched: Vec<_> = Kind::ALL
        .into_iter()
        .filter(|kind| !searched.contains(kind))
        .map(|kind| {
            let texts: Vec<_> = blocks
                .iter()
                .zip(&normalized)
                .filter(|(block, _)| block.kind == kind)
                .map(|(_, text)| text.as_str())
                .collect();
            (kind, rank::count_matches(terms, &texts))
        })
        .collect();
    let mut matches: Vec<_> = rank::rank(terms, &searched_texts)
        .into_iter()
        .map(|matched| {
            let block = searched_blocks[matched.index];
            (matched, block)
        })
        .collect();
    matches.sort_by(|(a, block_a), (b, block_b)| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| block_b.timestamp.cmp(&block_a.timestamp))
            .then_with(|| block_a.session_id.cmp(&block_b.session_id))
            .then_with(|| block_a.entry_id.cmp(&block_b.entry_id))
    });
    let total = matches.len();
    let hits = matches
        .into_iter()
        .take(limit)
        .map(|(matched, block)| output::Hit {
            block,
            score: matched.score,
            snippet: output::snippet(&block.text, terms.as_slice()),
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
