use crate::block::Kind;
use crate::context::ContextWindow;
use std::fmt::Write;

pub fn render(window: &ContextWindow) -> String {
    let mut output = format!(
        "Session {} around entry {}\n",
        window.session_id, window.anchor_id
    );
    if window.kinds != Kind::ALL {
        let kinds = window
            .kinds
            .iter()
            .map(Kind::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(output, "Kinds: {kinds}.");
    }
    for entry in &window.entries {
        let marker = if entry.id == window.anchor_id {
            '>'
        } else {
            ' '
        };
        let _ = writeln!(output, "{marker} {}  entry {}", entry.timestamp, entry.id);
        if entry.blocks.is_empty() {
            output.push_str("    [No conversation text.]\n");
        }
        for block in &entry.blocks {
            let _ = writeln!(output, "    {}", block.kind);
            for line in block.text.split_inclusive('\n') {
                output.push_str("    ");
                output.push_str(line);
                if !line.ends_with('\n') {
                    output.push('\n');
                }
            }
        }
        output.push('\n');
    }
    if let Some(fork) = &window.fork {
        let _ = writeln!(
            output,
            "Stopped at fork {}. Continuations: {}.",
            fork.entry_id,
            fork.children.join(", ")
        );
    }
    output
}
