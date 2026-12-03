use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use crate::{
    block::Kind,
    error::Error,
    harness::{EntryKind, FileRead, Harness, Role, Row},
    scope::SessionFile,
    time::TimeRange,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub session_id: String,
    pub started: String,
    pub cwd: String,
    pub name: Option<String>,
    pub last_activity: String,
    pub last_entry_id: String,
    pub user_messages: usize,
    pub assistant_messages: usize,
    pub first_user_text: Option<String>,
}

fn summarize(
    harness: Harness,
    file: &SessionFile,
    range: &TimeRange,
) -> Result<Option<SessionSummary>, Error> {
    let mut entries = Vec::new();
    let mut parents = HashSet::new();
    let mut user_messages = 0;
    let mut assistant_messages = 0;
    let mut first_user: Option<(String, String)> = None;
    let mut user_texts = HashMap::new();
    let read = harness.read(&file.path, |row| match row {
        Row::Entry(entry) if range.contains(entry.timestamp) => {
            if let Some(parent) = entry.parent_id {
                parents.insert(parent.to_owned());
            }
            let key = (entry.timestamp.to_owned(), entry.id.to_owned());
            match entry.kind {
                EntryKind::Message(Role::User) => {
                    user_messages += 1;
                    if first_user.as_ref().is_none_or(|first| key < *first) {
                        first_user = Some(key.clone());
                    }
                }
                EntryKind::Message(Role::Assistant) => assistant_messages += 1,
                EntryKind::Boundary(_) | EntryKind::Other => {}
            }
            entries.push(key);
        }
        Row::Block(block)
            if block.kind == Kind::User
                && range.contains(block.timestamp)
                && !user_texts.contains_key(block.entry_id) =>
        {
            user_texts.insert(
                block.entry_id.to_owned(),
                block.text.chars().take(1000).collect(),
            );
        }
        _ => {}
    })?;
    let FileRead::Read {
        session: Some(session),
    } = read
    else {
        return Ok(None);
    };
    let Some((last_activity, _)) = entries.iter().max() else {
        return Ok(None);
    };
    let last_activity = last_activity.clone();
    let (_, last_entry_id) = entries
        .into_iter()
        .filter(|(_, id)| !parents.contains(id))
        .max()
        .ok_or_else(|| Error::NoLeafEntry {
            session_id: file.session_id.clone(),
        })?;
    Ok(Some(SessionSummary {
        session_id: file.session_id.clone(),
        started: session.started,
        cwd: session.cwd,
        name: session.name,
        last_activity,
        last_entry_id,
        user_messages,
        assistant_messages,
        first_user_text: first_user.and_then(|(_, id)| user_texts.remove(&id)),
    }))
}

pub fn summaries(
    harness: Harness,
    files: &[SessionFile],
    range: &TimeRange,
) -> Result<Vec<SessionSummary>, Error> {
    // Collect in file order so the first read error does not depend on scheduling.
    let results: Vec<_> = files
        .par_iter()
        .map(|file| summarize(harness, file, range))
        .collect();
    let mut summaries = results
        .into_iter()
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>, _>>()?;
    summaries.sort_by(|a, b| {
        b.last_activity
            .cmp(&a.last_activity)
            .then_with(|| a.session_id.cmp(&b.session_id))
    });
    Ok(summaries)
}
