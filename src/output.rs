use crate::block::TextBlock;
use std::fmt::Write;

pub fn snippet(text: &str, terms: &[String]) -> String {
    let mut result = String::new();
    let mut whitespace = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !whitespace {
                result.push(' ');
            }
            whitespace = true;
        } else {
            result.push(c);
            whitespace = false;
        }
    }
    let lowercase = result.to_lowercase();
    let first = terms.iter().filter_map(|term| lowercase.find(term)).min();
    let mut offset = 0;
    let mut position: usize = 0;
    if let Some(first) = first {
        for c in result.chars() {
            let next = offset + c.to_lowercase().map(char::len_utf8).sum::<usize>();
            if next > first {
                break;
            }
            offset = next;
            position += 1;
        }
    }
    let start = position.saturating_sub(60);
    let count = result.chars().count();
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.extend(result.chars().skip(start).take(160));
    if count.saturating_sub(start) > 160 {
        snippet.push('…');
    }
    snippet
}

pub struct Hit<'a> {
    pub block: &'a TextBlock,
    pub score: f64,
    pub snippet: String,
}

pub fn render(hits: &[Hit], total: usize) -> String {
    let mut output = String::new();
    for (index, hit) in hits.iter().enumerate() {
        let block = hit.block;
        let _ = writeln!(
            output,
            "{}. {}  {}  session {}  entry {}  score {:.2}\n    {}\n",
            index + 1,
            block.timestamp,
            block.kind,
            block.session_id,
            block.entry_id,
            hit.score,
            hit.snippet
        );
    }
    if total == 0 {
        output.push_str("No matches in user, assistant.\n");
    } else if hits.len() < total {
        let _ = writeln!(
            output,
            "Showing {} of {} matches in user, assistant.",
            hits.len(),
            total
        );
    } else if total == 1 {
        output.push_str("1 match in user, assistant.\n");
    } else {
        let _ = writeln!(output, "{} matches in user, assistant.", total);
    }
    output
}
