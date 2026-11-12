use crate::{block::Kind, extract, normalize, output, rank, scope};

pub fn search(
    source: &scope::Source,
    terms: &rank::Terms,
    searched: &[crate::block::Kind],
    limit: usize,
    scope: &scope::Scope,
    range: &crate::time::TimeRange,
) -> anyhow::Result<String> {
    let selection = scope::select(scope::discover(source)?, scope)?;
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
    let hits: Vec<_> = matches
        .into_iter()
        .take(limit)
        .map(|(matched, block)| output::Hit {
            block,
            score: matched.score,
            snippet: output::snippet(&block.text, terms.as_slice()),
        })
        .collect();
    let mut rendered = output::render(&hits, total, searched, &not_searched);
    rendered.push_str(&output::selection_scope_line(
        source.harness,
        &selection,
        scope,
        range,
    ));
    Ok(rendered)
}
