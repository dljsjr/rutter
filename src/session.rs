use std::collections::HashMap;

use crate::block::Kind;
use crate::context::{Boundary, ContextBlock, ContextEntry, ContextWindow, Fork};
use crate::error::Error;
use crate::harness::{self, EntryKind, FileRead, Row};
use crate::scope::{self, SessionFile, Source};

pub struct ContextAnchor<'a> {
    pub session_id: &'a str,
    pub entry_id: &'a str,
}

struct Entry {
    timestamp: String,
    parent_id: Option<String>,
    boundary: Option<Boundary>,
}

struct Session {
    entries: HashMap<String, Entry>,
    blocks: HashMap<String, Vec<ContextBlock>>,
}

struct Graph<'a> {
    session: &'a Session,
    children: HashMap<&'a str, Vec<(&'a str, &'a Entry)>>,
}

fn session_not_found(source: &Source, session_id: &str) -> Error {
    Error::SessionNotFoundUnder {
        session_id: session_id.to_owned(),
        path: source.path().to_path_buf(),
    }
}

fn needs_nested(session_id: &str) -> bool {
    session_id.contains('/')
}

fn list_files(source: &Source, nested: bool) -> Result<Vec<SessionFile>, Error> {
    if nested {
        scope::list_nested(source)
    } else {
        scope::list(source)
    }
}

fn selected_file<'a>(
    source: &Source,
    files: &'a [SessionFile],
    session_id: &str,
) -> Result<&'a SessionFile, Error> {
    let nested = needs_nested(session_id);
    let matching: Vec<_> = files
        .iter()
        .filter(|file| file.session_id == session_id && (nested || file.parent.is_none()))
        .collect();
    match matching.as_slice() {
        [] => Err(session_not_found(source, session_id)),
        [file] => Ok(file),
        _ => {
            let mut paths: Vec<_> = matching.into_iter().map(|file| file.path.clone()).collect();
            paths.sort_unstable();
            Err(Error::AmbiguousSession {
                session_id: session_id.to_owned(),
                paths,
            })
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
) -> Result<ContextWindow, Error> {
    let files = list_files(source, needs_nested(session_id))?;
    let file = selected_file(source, &files, session_id)?;
    Session::read(source, file, kinds)?
        .graph()
        .window(session_id, anchor_id, before, after, kinds)
}

pub fn context_batch(
    source: &Source,
    anchors: &[ContextAnchor<'_>],
    before: usize,
    after: usize,
    kinds: &[Kind],
) -> Result<Vec<ContextWindow>, Error> {
    let files = list_files(
        source,
        anchors.iter().any(|anchor| needs_nested(anchor.session_id)),
    )?;
    let mut by_session: HashMap<_, Vec<_>> = HashMap::new();
    for (position, anchor) in anchors.iter().enumerate() {
        by_session
            .entry(anchor.session_id)
            .or_default()
            .push((position, anchor.entry_id));
    }

    let mut windows = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        let Some(requests) = by_session.remove(anchor.session_id) else {
            continue;
        };
        let file = selected_file(source, &files, anchor.session_id)?;
        let session = Session::read(source, file, kinds)?;
        let graph = session.graph();
        for (position, entry_id) in requests {
            let window = graph.window(anchor.session_id, entry_id, before, after, kinds)?;
            windows.push((position, window));
        }
    }
    windows.sort_unstable_by_key(|(position, _)| *position);
    Ok(windows.into_iter().map(|(_, window)| window).collect())
}

impl Session {
    fn read(source: &Source, file: &SessionFile, kinds: &[Kind]) -> Result<Self, Error> {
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
            return Err(session_not_found(source, &file.session_id));
        }
        Ok(Self { entries, blocks })
    }

    fn graph(&self) -> Graph<'_> {
        let mut children: HashMap<_, Vec<_>> = HashMap::new();
        for (id, entry) in &self.entries {
            if let Some(parent) = entry.parent_id.as_deref() {
                children
                    .entry(parent)
                    .or_default()
                    .push((id.as_str(), entry));
            }
        }
        Graph {
            session: self,
            children,
        }
    }
}

impl Graph<'_> {
    fn window(
        &self,
        session_id: &str,
        anchor_id: &str,
        before: usize,
        after: usize,
        kinds: &[Kind],
    ) -> Result<ContextWindow, Error> {
        let Some(anchor) = self.session.entries.get(anchor_id) else {
            return Err(Error::EntryNotFound {
                session_id: session_id.to_owned(),
                entry_id: anchor_id.to_owned(),
            });
        };

        let mut window = Vec::new();
        let mut current = anchor;
        let mut remaining = before;
        while remaining > 0 {
            let Some(id) = current.parent_id.as_deref() else {
                break;
            };
            let Some(entry) = self.session.entries.get(id) else {
                break;
            };
            if let Some((context, spends)) = self.shown(id, entry) {
                window.push(context);
                remaining -= usize::from(spends);
            }
            current = entry;
        }
        window.reverse();
        window.push(context_entry(
            anchor_id,
            anchor,
            self.session
                .blocks
                .get(anchor_id)
                .cloned()
                .unwrap_or_default(),
        ));

        let mut fork = None;
        let mut id = anchor_id;
        let mut remaining = after;
        while remaining > 0 {
            match self.children.get(id).map(Vec::as_slice).unwrap_or_default() {
                [] => break,
                [(child, entry)] => {
                    id = child;
                    if let Some((context, spends)) = self.shown(id, entry) {
                        window.push(context);
                        remaining -= usize::from(spends);
                    }
                }
                child_entries => {
                    let mut children: Vec<_> = child_entries
                        .iter()
                        .map(|&(child, _)| child.to_owned())
                        .collect();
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
    fn shown(&self, id: &str, entry: &Entry) -> Option<(ContextEntry, bool)> {
        match self.session.blocks.get(id) {
            Some(blocks) => Some((context_entry(id, entry, blocks.clone()), true)),
            None => entry
                .boundary
                .is_some()
                .then(|| (context_entry(id, entry, Vec::new()), false)),
        }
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
