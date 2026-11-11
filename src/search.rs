use std::path::Path;

use crate::{block::Kind, extract, normalize, output, rank};

pub fn search(
    root: &Path,
    keyword: &str,
    searched: &[crate::block::Kind],
    limit: usize,
) -> anyhow::Result<String> {
    let blocks = extract::text_blocks(root)?;
    let texts: Vec<_> = blocks.iter().map(|block| block.text.as_str()).collect();
    let normalized = normalize::normalize_all(&texts);
    let terms = rank::terms(keyword);
    let mut searched_blocks = Vec::new();
    let mut searched_texts = Vec::new();
    let mut other_texts: Vec<_> = Kind::ALL
        .into_iter()
        .filter(|kind| !searched.contains(kind))
        .map(|kind| (kind, Vec::new()))
        .collect();
    for (block, text) in blocks.iter().zip(normalized) {
        if searched.contains(&block.kind) {
            searched_blocks.push(block);
            searched_texts.push(text);
        } else if let Some((_, texts)) =
            other_texts.iter_mut().find(|(kind, _)| *kind == block.kind)
        {
            texts.push(text);
        }
    }
    let not_searched: Vec<_> = other_texts
        .iter()
        .map(|(kind, texts)| (*kind, rank::count_matches(&terms, texts)))
        .collect();
    let mut matches: Vec<_> = rank::rank(&terms, &searched_texts)
        .into_iter()
        .filter_map(|matched| {
            searched_blocks
                .get(matched.index)
                .map(|&block| (matched, block))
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
            snippet: output::snippet(&block.text, &terms),
        })
        .collect();
    Ok(output::render(&hits, total, searched, &not_searched))
}
