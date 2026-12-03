use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::json::Text;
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

fn session_id(name: &str) -> Option<&str> {
    const TIME: &[u8] = b"0000-00-00T00-00-00-";
    let rest = name.strip_prefix("rollout-")?;
    let rest = rest
        .strip_suffix(".jsonl.zst")
        .or_else(|| rest.strip_suffix(".jsonl"))?;
    Some(match rest.split_at_checked(TIME.len()) {
        Some((time, id))
            if time.bytes().zip(TIME).all(|(byte, &expected)| {
                byte == expected || (expected == b'0' && byte.is_ascii_digit())
            }) =>
        {
            id
        }
        _ => rest,
    })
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
        .and_then(session_id)
        .map(str::to_owned)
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
        parent: parent.map(std::borrow::Cow::into_owned),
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
            Entry::Occupied(mut best) if copy < *best.get() => {
                best.insert(copy);
            }
            Entry::Occupied(_) => {}
            Entry::Vacant(slot) => {
                slot.insert(copy);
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
