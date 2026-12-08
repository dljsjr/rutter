use crate::block::Kind;
use crate::context::{Boundary, ContextWindow};
use std::fmt::Write;

pub fn render(window: &ContextWindow) -> String {
    let mut output = String::new();
    render_window(&mut output, window);
    output
}

pub fn render_batch(windows: &[ContextWindow]) -> String {
    let mut output = String::new();
    for window in windows {
        if !output.is_empty() && !output.ends_with("\n\n") {
            output.push('\n');
        }
        render_window(&mut output, window);
    }
    output
}

fn render_window(output: &mut String, window: &ContextWindow) {
    let _ = writeln!(
        output,
        "Session {} around entry {}",
        window.session_id, window.anchor_id
    );
    if window.kinds != Kind::SHOWN {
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
        match &entry.boundary {
            Some(boundary) => {
                let _ = writeln!(output, "    [{}]", mark(boundary));
            }
            None if entry.blocks.is_empty() => output.push_str("    [No conversation text.]\n"),
            None => {}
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
}

fn mark(boundary: &Boundary) -> String {
    match boundary {
        Boundary::Compaction {
            first_kept: Some(id),
        } => format!(
            "Compaction: from here the model sees a summary in place of the entries before entry {id}."
        ),
        Boundary::Compaction { first_kept: None } => {
            "Compaction: from here the model sees a summary in place of all earlier entries.".into()
        }
        Boundary::BranchSummary => {
            "Branch summary: from here the model sees a summary of another branch.".into()
        }
    }
}
