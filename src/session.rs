use std::collections::HashMap;

use crate::block::Kind;
use crate::context::{Boundary, ContextBlock, ContextEntry, ContextWindow, Fork};
use crate::harness::{self, EntryKind, FileRead, Row};
use crate::scope::{self, SessionFile, Source};

struct Entry {
    timestamp: String,
    parent_id: Option<String>,
    boundary: Option<Boundary>,
}

fn session_not_found(source: &Source, session_id: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "session {session_id} not found under {}",
        source.path().display()
    )
}

fn selected_file(source: &Source, session_id: &str) -> anyhow::Result<SessionFile> {
    let files = if session_id.contains('/') {
        scope::list_nested(source)?
    } else {
        scope::list(source)?
    };
    let mut matching: Vec<_> = files
        .into_iter()
        .filter(|file| file.session_id == session_id)
        .collect();
    match matching.len() {
        0 => Err(session_not_found(source, session_id)),
        1 => Ok(matching.remove(0)),
        count => {
            matching.sort_unstable_by(|a, b| a.path.cmp(&b.path));
            let paths = matching
                .iter()
                .map(|file| file.path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ");
            anyhow::bail!(
                "ambiguous session {session_id}: {count} files match: {paths}. Name the folder of one with --session-dir"
            )
        }
    }
}

pub fn context(
    source: &Source,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
    kinds: &[Kind],
) -> anyhow::Result<ContextWindow> {
    let file = selected_file(source, session_id)?;
    let mut entries = HashMap::new();
    let mut blocks: HashMap<String, Vec<ContextBlock>> = HashMap::new();
    let read = source.harness.read(&file.path, |row| match row {
        Row::Entry(entry) => {
            entries.insert(
                entry.id.to_owned(),
                Entry {
                    timestamp: entry.timestamp.to_owned(),
                    parent_id: entry.parent_id.map(str::to_owned),
                    boundary: match entry.kind {
                        EntryKind::Boundary(boundary) => Some(boundary.into()),
                        EntryKind::Message(_) | EntryKind::Other => None,
                    },
                },
            );
        }
        Row::Block(block) if kinds.contains(&block.kind) => {
            blocks
                .entry(block.entry_id.to_owned())
                .or_default()
                .push(ContextBlock {
                    kind: block.kind,
                    text: block.text.to_owned(),
                });
        }
        Row::Block(_) => {}
    })?;
    if read == FileRead::Missing {
        return Err(session_not_found(source, session_id));
    }
    let Some(anchor) = entries.get(anchor_id) else {
        anyhow::bail!("entry {anchor_id} not found in session {session_id}");
    };
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for (id, entry) in &entries {
        if let Some(parent) = entry.parent_id.as_deref() {
            children.entry(parent).or_default().push(id);
        }
    }

    let mut window = Vec::new();
    let mut current = anchor;
    let mut remaining = before;
    while remaining > 0 {
        let Some(id) = current.parent_id.as_deref() else {
            break;
        };
        let Some(entry) = entries.get(id) else { break };
        if let Some((context, spends)) = shown(id, entry, &mut blocks) {
            window.push(context);
            remaining -= usize::from(spends);
        }
        current = entry;
    }
    window.reverse();
    window.push(context_entry(
        anchor_id,
        anchor,
        blocks.remove(anchor_id).unwrap_or_default(),
    ));

    let mut fork = None;
    let mut id = anchor_id;
    let mut remaining = after;
    while remaining > 0 {
        match children.get(id).map(Vec::as_slice).unwrap_or_default() {
            [] => break,
            [child] => {
                id = child;
                if let Some((context, spends)) = shown(id, &entries[id], &mut blocks) {
                    window.push(context);
                    remaining -= usize::from(spends);
                }
            }
            child_ids => {
                let mut children: Vec<_> =
                    child_ids.iter().map(|&child| child.to_owned()).collect();
                children.sort_unstable();
                fork = Some(Fork {
                    entry_id: id.to_owned(),
                    children,
                });
                break;
            }
        }
    }
    Ok(ContextWindow {
        session_id: session_id.into(),
        anchor_id: anchor_id.into(),
        kinds: kinds.to_vec(),
        entries: window,
        fork,
    })
}

/// The entry as the window shows it, and whether it spends `--before` or `--after`.
fn shown(
    id: &str,
    entry: &Entry,
    blocks: &mut HashMap<String, Vec<ContextBlock>>,
) -> Option<(ContextEntry, bool)> {
    match blocks.remove(id) {
        Some(blocks) => Some((context_entry(id, entry, blocks), true)),
        None => entry
            .boundary
            .is_some()
            .then(|| (context_entry(id, entry, Vec::new()), false)),
    }
}

fn context_entry(id: &str, entry: &Entry, blocks: Vec<ContextBlock>) -> ContextEntry {
    ContextEntry {
        id: id.to_owned(),
        timestamp: entry.timestamp.clone(),
        boundary: entry.boundary.clone(),
        blocks,
    }
}

impl From<harness::Boundary<'_>> for Boundary {
    fn from(boundary: harness::Boundary<'_>) -> Self {
        match boundary {
            harness::Boundary::Compaction { first_kept } => Self::Compaction {
                first_kept: first_kept.map(str::to_owned),
            },
            harness::Boundary::BranchSummary => Self::BranchSummary,
        }
    }
}
