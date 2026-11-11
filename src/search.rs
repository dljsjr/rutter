use std::path::Path;

use crate::{extract, normalize, output, rank};

pub fn search(root: &Path, keyword: &str, limit: usize) -> anyhow::Result<String> {
    let blocks = extract::text_blocks(root)?;
    let texts: Vec<_> = blocks.iter().map(|block| block.text.as_str()).collect();
    let normalized = normalize::normalize_all(&texts);
    let terms = rank::terms(keyword);
    let mut matches: Vec<_> = rank::rank(&terms, &normalized)
        .into_iter()
        .filter_map(|matched| blocks.get(matched.index).map(|block| (matched, block)))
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
    Ok(output::render(&hits, total))
}
