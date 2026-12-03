use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::value::RawValue;

use super::json::{Text, object, unicode_escapes_are_paired};
use super::{Block, Entry, EntryKind, Role, Row, SessionRow};
use crate::block::Kind;
use crate::scope::{Location, SessionFile, read_or_missing};

#[derive(Deserialize)]
struct FirstLine<'a> {
    #[serde(rename = "type", borrow)]
    kind: Text<'a>,
    #[serde(borrow)]
    payload: Option<Meta<'a>>,
}

#[derive(Deserialize)]
struct Meta<'a> {
    #[serde(borrow)]
    id: Option<Text<'a>>,
    #[serde(borrow)]
    session_id: Option<Text<'a>>,
    #[serde(borrow)]
    parent_thread_id: Option<Text<'a>>,
    #[serde(borrow)]
    timestamp: Option<Text<'a>>,
    #[serde(borrow)]
    cwd: Option<Text<'a>>,
}

fn session_meta(line: &str) -> Option<Meta<'_>> {
    let first = serde_json::from_str::<FirstLine<'_>>(line).ok()?;
    if first.kind.0 != "session_meta" {
        return None;
    }
    first.payload
}

/// The session id of the caller: its thread, under its root when it is a sub-agent.
pub(super) fn caller(thread: Option<String>, root: Option<String>) -> Option<String> {
    let thread = thread?;
    Some(match root {
        Some(root) if root != thread => format!("{root}/{thread}"),
        _ => thread,
    })
}

/// A caller leaves out each file of its thread, rewinds included. A top-level
/// caller also leaves out its sub-agents; a sub-agent leaves out its root but
/// not the other sub-agents of the root.
pub(super) fn covers(active: &str, file: &SessionFile) -> bool {
    let of_thread = |thread: &str| {
        file.session_id
            .strip_prefix(thread)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
    };
    match active.split_once('/') {
        Some((root, _)) => of_thread(active) || of_thread(root),
        None => of_thread(active) || file.parent.as_deref() == Some(active),
    }
}

pub(super) fn starts_session(first_line: &str) -> bool {
    session_meta(first_line).is_some()
}

/// The name of a rollout file without its extension.
fn rollout_stem(name: &str) -> Option<&str> {
    if !name.starts_with("rollout-") {
        return None;
    }
    name.strip_suffix(".jsonl.zst")
        .or_else(|| name.strip_suffix(".jsonl"))
}

pub(super) fn session_id(stem: &str) -> &str {
    const TIME: &[u8] = b"0000-00-00T00-00-00-";
    let rest = stem.strip_prefix("rollout-").unwrap_or(stem);
    match rest.split_at_checked(TIME.len()) {
        Some((time, id))
            if time.bytes().zip(TIME).all(|(byte, &expected)| {
                byte == expected || (expected == b'0' && byte.is_ascii_digit())
            }) =>
        {
            id
        }
        _ => rest,
    }
}

fn rollouts(directory: &Path, deep: bool, found: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    let Some(entries) = read_or_missing(fs::read_dir(directory), directory)? else {
        return Ok(());
    };
    for entry in entries {
        let Some(entry) = read_or_missing(entry, directory)? else {
            continue;
        };
        let path = entry.path();
        let Some(file_type) = read_or_missing(entry.file_type(), &path)? else {
            continue;
        };
        if file_type.is_dir() {
            if deep {
                rollouts(&path, deep, found)?;
            }
        } else {
            found.push(path);
        }
    }
    Ok(())
}

fn session_file(path: PathBuf) -> anyhow::Result<Option<SessionFile>> {
    let Some(session_id) = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(rollout_stem)
        .map(|stem| session_id(stem).to_owned())
    else {
        return Ok(None);
    };
    let Some(mut reader) = read_or_missing(super::open(&path), &path)? else {
        return Ok(None);
    };
    let mut line = String::new();
    let read = reader.read_line(&mut line);
    if read
        .as_ref()
        .is_err_and(|error| error.kind() == io::ErrorKind::InvalidData)
        || read_or_missing(read, &path)?.is_none()
    {
        return Ok(None);
    }
    let Some(meta) = session_meta(&line) else {
        return Ok(None);
    };
    let parent = meta
        .session_id
        .or(meta.parent_thread_id)
        .map(|Text(root)| root)
        .filter(|root| meta.id.as_ref().is_none_or(|Text(id)| id != root));
    Ok(Some(SessionFile {
        session_id: match &parent {
            Some(root) => format!("{root}/{session_id}"),
            None => session_id,
        },
        project_dir: meta.cwd.map(|Text(cwd)| cwd.into_owned()),
        parent: parent.map(Cow::into_owned),
        path,
    }))
}

pub(super) fn list(location: &Location) -> anyhow::Result<Vec<SessionFile>> {
    let mut active = Vec::new();
    let mut archived = Vec::new();
    match location {
        Location::Root(home) => {
            rollouts(&home.join("sessions"), true, &mut active)?;
            rollouts(&home.join("archived_sessions"), false, &mut archived)?;
        }
        Location::SessionDir(directory) => rollouts(directory, false, &mut active)?,
    }
    // One copy of each rollout: the copy in sessions/ first, then the plain one.
    let mut copies: HashMap<PathBuf, (bool, bool, PathBuf)> = HashMap::new();
    let candidates = active
        .into_iter()
        .map(|path| (false, path))
        .chain(archived.into_iter().map(|path| (true, path)));
    for (archived, path) in candidates {
        let Some(name) = path.file_name().map(Path::new) else {
            continue;
        };
        let compressed = name.extension().is_some_and(|extension| extension == "zst");
        let rollout = if compressed {
            name.with_extension("")
        } else {
            name.to_path_buf()
        };
        let copy = (archived, compressed, path);
        match copies.entry(rollout) {
            hash_map::Entry::Vacant(slot) => {
                slot.insert(copy);
            }
            hash_map::Entry::Occupied(mut best) => {
                if copy < *best.get() {
                    best.insert(copy);
                }
            }
        }
    }
    let mut paths: Vec<PathBuf> = copies.into_values().map(|(_, _, path)| path).collect();
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        if let Some(file) = session_file(path)? {
            files.push(file);
        }
    }
    let projects: HashMap<String, Option<String>> = files
        .iter()
        .filter(|file| file.parent.is_none())
        .map(|file| (file.session_id.clone(), file.project_dir.clone()))
        .collect();
    for file in &mut files {
        if let Some(project) = file.parent.as_ref().and_then(|root| projects.get(root)) {
            file.project_dir.clone_from(project);
        }
    }
    Ok(files)
}

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(borrow)]
    timestamp: Option<Text<'a>>,
    ordinal: Option<u64>,
    #[serde(rename = "type", borrow)]
    kind: Text<'a>,
    #[serde(borrow)]
    payload: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Item<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(borrow)]
    role: Option<Text<'a>>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
    #[serde(rename = "internal_chat_message_metadata_passthrough", borrow)]
    passthrough: Option<Passthrough<'a>>,
}

#[derive(Deserialize)]
struct Passthrough<'a> {
    #[serde(borrow)]
    content_item_kinds: Option<Vec<Text<'a>>>,
}

#[derive(Default, Deserialize)]
struct Part<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(borrow)]
    text: Option<Text<'a>>,
}

fn parts(content: Option<&RawValue>) -> Vec<Part<'_>> {
    content
        .and_then(|content| serde_json::from_str::<Vec<&RawValue>>(content.get()).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|part| object::<Part<'_>>(part).unwrap_or_default())
        .collect()
}

/// The searchable text of a message: what the user typed, in the parts that
/// Codex marks as the user's, or the assistant's output text.
fn message(item: Item<'_>) -> Option<(Role, Kind, Vec<Cow<'_, str>>)> {
    let parts = parts(item.content);
    let (role, kind, texts): (_, _, Vec<_>) = match item.role?.0.as_ref() {
        "user" => {
            let kinds = item
                .passthrough
                .and_then(|passthrough| passthrough.content_item_kinds)
                .unwrap_or_default();
            let typed = parts
                .into_iter()
                .zip(kinds)
                .filter(|(_, Text(kind))| kind.starts_with("user."))
                .filter_map(|(part, _)| part.text);
            (Role::User, Kind::User, typed.collect())
        }
        "assistant" => {
            let output = parts
                .into_iter()
                .filter(|part| {
                    part.kind
                        .as_ref()
                        .is_some_and(|Text(kind)| kind == "output_text")
                })
                .filter_map(|part| part.text);
            (Role::Assistant, Kind::Assistant, output.collect())
        }
        _ => return None,
    };
    let texts = texts
        .into_iter()
        .map(|Text(text)| text)
        .filter(|text| !text.is_empty())
        .collect();
    Some((role, kind, texts))
}

#[derive(Default)]
pub(super) struct Reader {
    session: Option<SessionRow>,
    previous: Option<String>,
}

impl Reader {
    pub(super) fn line(&mut self, line: &str, visit: &mut impl FnMut(Row<'_>)) {
        if !line.trim_start().starts_with('{') || !unicode_escapes_are_paired(line) {
            return;
        }
        let Ok(line) = serde_json::from_str::<Line<'_>>(line) else {
            return;
        };
        match line.kind.0.as_ref() {
            "session_meta" => self.session_meta(line.payload),
            "response_item" => self.response_item(&line, visit),
            _ => {}
        }
    }

    fn response_item(&mut self, line: &Line<'_>, visit: &mut impl FnMut(Row<'_>)) {
        let (Some(ordinal), Some(Text(timestamp)), Some(item)) = (
            line.ordinal,
            &line.timestamp,
            line.payload.and_then(object::<Item<'_>>),
        ) else {
            return;
        };
        if item
            .kind
            .as_ref()
            .is_some_and(|Text(kind)| kind == "message")
            && let Some((role, kind, texts)) = message(item)
        {
            self.entry(
                ordinal,
                timestamp,
                EntryKind::Message(role),
                kind,
                &texts,
                visit,
            );
        }
    }

    fn entry(
        &mut self,
        ordinal: u64,
        timestamp: &str,
        entry_kind: EntryKind<'_>,
        kind: Kind,
        texts: &[Cow<'_, str>],
        visit: &mut impl FnMut(Row<'_>),
    ) {
        if texts.is_empty() {
            return;
        }
        let id = ordinal.to_string();
        visit(Row::Entry(Entry {
            id: &id,
            parent_id: self.previous.as_deref(),
            timestamp,
            kind: entry_kind,
        }));
        for (text, ordinal) in texts.iter().zip(1u32..) {
            visit(Row::Block(Block {
                entry_id: &id,
                timestamp,
                ordinal,
                kind,
                text,
                tool: None,
            }));
        }
        self.previous = Some(id);
    }

    fn session_meta(&mut self, payload: Option<&RawValue>) {
        if self.session.is_some() {
            return;
        }
        if let Some(Meta {
            timestamp: Some(Text(started)),
            cwd: Some(Text(cwd)),
            ..
        }) = payload.and_then(object::<Meta<'_>>)
        {
            self.session = Some(SessionRow {
                started: started.into_owned(),
                cwd: cwd.into_owned(),
                name: None,
            });
        }
    }

    pub(super) fn finish(self, _visit: &mut impl FnMut(Row<'_>)) -> Option<SessionRow> {
        self.session
    }
}
