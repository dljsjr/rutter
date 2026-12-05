use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::value::RawValue;

mod inner;

use super::json::{Text, object, string, tool_call_text, unicode_escapes_are_paired};
use super::{Block, Boundary, Entry, EntryKind, InnerVisitor, Role, Row, SessionRow, Tool};
use crate::block::Kind;
use crate::error::Error;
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

fn rollouts(directory: &Path, deep: bool, found: &mut Vec<PathBuf>) -> Result<(), Error> {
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

fn session_file(path: PathBuf) -> Result<Option<SessionFile>, Error> {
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

pub(super) fn list(location: &Location) -> Result<Vec<SessionFile>, Error> {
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
    #[serde(borrow)]
    summary: Option<&'a RawValue>,
    #[serde(borrow)]
    call_id: Option<Text<'a>>,
    #[serde(borrow)]
    name: Option<Text<'a>>,
    #[serde(borrow)]
    namespace: Option<Text<'a>>,
    #[serde(borrow)]
    input: Option<Text<'a>>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
    #[serde(borrow)]
    output: Option<&'a RawValue>,
    #[serde(borrow)]
    id: Option<Text<'a>>,
    #[serde(borrow)]
    action: Option<&'a RawValue>,
    #[serde(borrow)]
    revised_prompt: Option<Text<'a>>,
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

/// One searchable block of an entry.
struct Piece<'a> {
    kind: Kind,
    text: Cow<'a, str>,
    tool: Option<Mark<'a>>,
}

enum Mark<'a> {
    Call {
        id: Cow<'a, str>,
        name: Cow<'a, str>,
    },
    Result {
        call_id: Cow<'a, str>,
        error: bool,
    },
}

impl Mark<'_> {
    fn tool(&self) -> Tool<'_> {
        match self {
            Self::Call { id, name } => Tool::Call { id, name },
            Self::Result { call_id, error } => Tool::Result {
                call_id,
                error: *error,
            },
        }
    }
}

/// The start of each block that Codex itself classifies as harness context in
/// user messages that carry no content kinds (`contextual_user_message.rs`).
const HARNESS_CONTEXT: [&str; 15] = [
    "# AGENTS.md instructions",
    "<environment_context>",
    "<external_",
    "<agent_message_board_notification>",
    "<skill>",
    "<user_shell_command>",
    "<turn_aborted>",
    "<subagent_notification>",
    "<codex_internal_context",
    "<goal_context>",
    "<recommended_plugins>",
    "<hook_prompt",
    "Warning: The maximum number of unified exec processes you can keep open is",
    "Warning: Your account was flagged for potentially high-risk cyber activity",
    "Warning: apply_patch was requested via ",
];

/// The kinds of developer message parts that are not the system prompt.
const DEVELOPER_CONTEXT: [&str; 2] = ["hooks.additional_context", "generic.turn_aborted"];

fn is_harness_context(text: &str) -> bool {
    let text = text.trim_start();
    HARNESS_CONTEXT
        .iter()
        .any(|marker| text.starts_with(marker))
}

/// The searchable text of a message: what the user typed and the harness
/// context around it, in the parts that Codex marks, or the assistant's
/// output text.
fn message(item: Item<'_>) -> Option<(EntryKind<'static>, Vec<Piece<'_>>)> {
    let parts = parts(item.content);
    let texts: Vec<_> = match item.role?.0.as_ref() {
        "user" => match item
            .passthrough
            .and_then(|passthrough| passthrough.content_item_kinds)
        {
            Some(kinds) => parts
                .into_iter()
                .zip(kinds)
                .filter_map(|(part, Text(kind))| {
                    let kind = if kind.starts_with("user.") {
                        Kind::User
                    } else {
                        Kind::CustomMessage
                    };
                    Some((kind, part.text?.0))
                })
                .collect(),
            None => parts
                .into_iter()
                .filter_map(|part| {
                    let Text(text) = part.text?;
                    let kind = if is_harness_context(&text) {
                        Kind::CustomMessage
                    } else {
                        Kind::User
                    };
                    Some((kind, text))
                })
                .collect(),
        },
        "developer" => parts
            .into_iter()
            .zip(
                item.passthrough
                    .and_then(|passthrough| passthrough.content_item_kinds)
                    .unwrap_or_default(),
            )
            .filter(|(_, Text(kind))| DEVELOPER_CONTEXT.contains(&kind.as_ref()))
            .filter_map(|(part, _)| Some((Kind::CustomMessage, part.text?.0)))
            .collect(),
        "assistant" => parts
            .into_iter()
            .filter(|part| {
                part.kind
                    .as_ref()
                    .is_some_and(|Text(kind)| kind == "output_text")
            })
            .filter_map(|part| Some((Kind::Assistant, part.text?.0)))
            .collect(),
        _ => return None,
    };
    let pieces: Vec<_> = texts
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .map(|(kind, text)| Piece {
            kind,
            text,
            tool: None,
        })
        .collect();
    let entry_kind = if pieces.iter().any(|piece| piece.kind == Kind::User) {
        EntryKind::Message(Role::User)
    } else if pieces.iter().any(|piece| piece.kind == Kind::Assistant) {
        EntryKind::Message(Role::Assistant)
    } else {
        EntryKind::Other
    };
    Some((entry_kind, pieces))
}

fn pieces<'a>(kind: Kind, parts: impl IntoIterator<Item = Part<'a>>) -> Vec<Piece<'a>> {
    parts
        .into_iter()
        .filter_map(|part| part.text)
        .filter(|Text(text)| !text.is_empty())
        .map(|Text(text)| Piece {
            kind,
            text,
            tool: None,
        })
        .collect()
}

/// The text of each part of a tool's output, which is one string or a list
/// of parts of which some hold text.
fn output_parts(output: Option<&RawValue>) -> Vec<Option<Cow<'_, str>>> {
    match output {
        Some(output) if output.get().starts_with('"') => vec![string(output)],
        _ => parts(output)
            .into_iter()
            .map(|part| part.text.map(|Text(text)| text))
            .collect(),
    }
}

/// Whether the first part is the status line that Codex writes for a script
/// that stopped with an error.
fn script_failed(parts: &[Option<Cow<'_, str>>]) -> bool {
    parts
        .first()
        .and_then(Option::as_deref)
        .is_some_and(|header| header.split('\n').next() == Some("Script failed"))
}

enum ItemRead<'a> {
    Blocks(EntryKind<'static>, Vec<Piece<'a>>),
    Output {
        call_id: Option<Cow<'a, str>>,
        texts: Vec<Cow<'a, str>>,
        script_failed: bool,
    },
}

fn item_blocks(item: Item<'_>) -> Option<ItemRead<'_>> {
    const ASSISTANT: EntryKind<'static> = EntryKind::Message(Role::Assistant);
    let (entry_kind, pieces) = match item.kind.as_ref().map(|Text(kind)| kind.as_ref()) {
        Some("message") => message(item)?,
        Some("agent_message") => (EntryKind::Other, agent_message(item)),
        Some("reasoning") => (ASSISTANT, reasoning(item)),
        Some("custom_tool_call") => (ASSISTANT, custom_tool_call(item)),
        Some("function_call") => (ASSISTANT, function_call(item)),
        Some("local_shell_call") => (
            ASSISTANT,
            built_in_call(
                "local_shell",
                item.call_id.or(item.id),
                tool_call_text("local_shell", item.action),
            ),
        ),
        Some("web_search_call") => (
            ASSISTANT,
            built_in_call(
                "web_search",
                item.id,
                tool_call_text("web_search", item.action),
            ),
        ),
        Some("tool_search_call") => (
            ASSISTANT,
            built_in_call(
                "tool_search",
                item.call_id,
                tool_call_text("tool_search", item.arguments),
            ),
        ),
        Some("image_generation_call") => {
            let text = match item.revised_prompt {
                Some(Text(prompt)) => Cow::Owned(format!("image_generation {prompt}")),
                None => Cow::Borrowed("image_generation"),
            };
            (
                ASSISTANT,
                built_in_call("image_generation", item.id, Some(text)),
            )
        }
        Some("custom_tool_call_output" | "function_call_output") => {
            let parts = output_parts(item.output);
            return Some(ItemRead::Output {
                call_id: item.call_id.map(|Text(call_id)| call_id),
                script_failed: script_failed(&parts),
                texts: parts.into_iter().flatten().collect(),
            });
        }
        _ => return None,
    };
    Some(ItemRead::Blocks(entry_kind, pieces))
}

/// A call of a tool with JSON arguments, which Codex writes as a JSON string.
/// Its name joins the namespace, unless the name already starts with it.
fn function_call(item: Item<'_>) -> Vec<Piece<'_>> {
    let Some(Text(name)) = item.name else {
        return Vec::new();
    };
    let name = match item.namespace {
        Some(Text(namespace)) if !name.starts_with(namespace.as_ref()) => {
            Cow::Owned(format!("{namespace}.{name}"))
        }
        _ => name,
    };
    let text = match item.arguments {
        Some(arguments) => {
            let decoded = string(arguments);
            let raw = decoded.as_deref().unwrap_or(arguments.get());
            let text = serde_json::from_str::<&RawValue>(raw)
                .ok()
                .and_then(|json| tool_call_text(&name, Some(json)))
                .map(Cow::into_owned);
            Cow::Owned(text.unwrap_or_else(|| format!("{name} {raw}")))
        }
        None => name.clone(),
    };
    vec![Piece {
        kind: Kind::ToolCall,
        text,
        tool: item.call_id.map(|Text(id)| Mark::Call { id, name }),
    }]
}

/// A call of a tool that the Responses API runs or that Codex has built in.
/// It has no name of its own, so its type names it.
fn built_in_call<'a>(
    name: &'static str,
    id: Option<Text<'a>>,
    text: Option<Cow<'a, str>>,
) -> Vec<Piece<'a>> {
    let Some(text) = text else {
        return Vec::new();
    };
    vec![Piece {
        kind: Kind::ToolCall,
        text,
        tool: id.map(|Text(id)| Mark::Call {
            id,
            name: Cow::Borrowed(name),
        }),
    }]
}

/// A call of a tool that has a name and free-form input, such as code mode's `exec`.
fn custom_tool_call(item: Item<'_>) -> Vec<Piece<'_>> {
    let Some(Text(name)) = item.name else {
        return Vec::new();
    };
    let text = match &item.input {
        Some(Text(input)) => Cow::Owned(format!("{name} {input}")),
        None => name.clone(),
    };
    vec![Piece {
        kind: Kind::ToolCall,
        text,
        tool: item.call_id.map(|Text(id)| Mark::Call { id, name }),
    }]
}

/// The readable reasoning: its summary, then the raw text that some models write.
fn reasoning(item: Item<'_>) -> Vec<Piece<'_>> {
    pieces(
        Kind::Thinking,
        parts(item.summary).into_iter().chain(parts(item.content)),
    )
}

/// The plain text of a message between agents. Its encrypted parts hold no text.
fn agent_message(item: Item<'_>) -> Vec<Piece<'_>> {
    pieces(Kind::CustomMessage, parts(item.content))
}

#[derive(Default)]
pub(super) struct Reader {
    session: Option<SessionRow>,
    previous: Option<String>,
    line_number: u64,
    pending: HashMap<String, Pending>,
    /// The open `exec` calls, oldest first. The outcomes of the calls that a
    /// script makes carry ids of their own, so they belong to the latest one.
    scripts: Vec<String>,
    /// Filled only for a read of inner calls.
    script_times: inner::Scripts,
}

/// A tool call whose output has not come yet, and what its outcomes recorded.
#[derive(Default)]
struct Pending {
    /// A code-mode `exec` call, whose script calls other tools.
    script: bool,
    error: bool,
    /// The failure texts of the calls that its script made.
    failures: Vec<String>,
}

#[derive(Deserialize)]
struct Event<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(borrow)]
    item: Option<&'a RawValue>,
    #[serde(borrow)]
    call_id: Option<Text<'a>>,
    #[serde(borrow)]
    success: Option<&'a RawValue>,
    #[serde(borrow)]
    stdout: Option<Text<'a>>,
    #[serde(borrow)]
    stderr: Option<Text<'a>>,
    #[serde(borrow)]
    result: Option<&'a RawValue>,
    #[serde(borrow)]
    error: Option<&'a RawValue>,
}

/// A turn item that records how a tool call ended.
#[derive(Deserialize)]
struct OutcomeItem<'a> {
    #[serde(rename = "type", borrow)]
    kind: Option<Text<'a>>,
    #[serde(borrow)]
    id: Option<Text<'a>>,
    #[serde(borrow)]
    aggregated_output: Option<Text<'a>>,
    #[serde(borrow)]
    stdout: Option<Text<'a>>,
    #[serde(borrow)]
    stderr: Option<Text<'a>>,
    #[serde(borrow)]
    error: Option<&'a RawValue>,
    #[serde(borrow)]
    status: Option<Text<'a>>,
    #[serde(borrow)]
    result: Option<&'a RawValue>,
}

/// The result of an MCP tool, as Codex records it.
#[derive(Deserialize)]
struct ToolResult<'a> {
    #[serde(borrow)]
    content: Option<&'a RawValue>,
    #[serde(rename = "isError", borrow)]
    is_error_camel: Option<&'a RawValue>,
    #[serde(rename = "is_error", borrow)]
    is_error_snake: Option<&'a RawValue>,
}

impl ToolResult<'_> {
    fn is_error(&self) -> bool {
        [self.is_error_camel, self.is_error_snake]
            .into_iter()
            .flatten()
            .any(|flag| flag.get() == "true")
    }
}

/// The legacy result of an MCP tool: a Rust `Result` as serde writes it.
#[derive(Deserialize)]
struct McpResult<'a> {
    #[serde(rename = "Ok", borrow)]
    ok: Option<&'a RawValue>,
    #[serde(rename = "Err", borrow)]
    err: Option<&'a RawValue>,
}

/// The error of a turn that failed, which stopped the agent: Codex retries a
/// request before it records one.
#[derive(Deserialize)]
struct TurnError<'a> {
    #[serde(borrow)]
    message: Option<Text<'a>>,
    #[serde(borrow)]
    codex_error_info: Option<&'a RawValue>,
}

/// The kind of a struct-like error, as serde writes an enum: `{"<kind>": {…}}`.
#[derive(Deserialize)]
struct ErrorInfo<'a> {
    #[serde(borrow)]
    active_turn_not_steerable: Option<&'a RawValue>,
}

/// Whether Codex counts the error as a failure of the turn
/// (`CodexErrorInfo::affects_turn_status`).
fn affects_turn(info: Option<&RawValue>) -> bool {
    let Some(info) = info else {
        return true;
    };
    let rollback = string(info).is_some_and(|kind| kind == "thread_rollback_failed");
    let not_steerable =
        object::<ErrorInfo<'_>>(info).is_some_and(|info| info.active_turn_not_steerable.is_some());
    !rollback && !not_steerable
}

fn turn_error(error: &RawValue) -> Option<Cow<'_, str>> {
    let error = object::<TurnError<'_>>(error)?;
    if !affects_turn(error.codex_error_info) {
        return None;
    }
    let Text(message) = error.message?;
    Some(message).filter(|message| !message.is_empty())
}

/// How one tool call ended, as an event of Codex records it.
struct Outcome<'a> {
    id: Cow<'a, str>,
    failed: bool,
    /// Why the call failed, when Codex wrote it.
    failures: Vec<Cow<'a, str>>,
}

#[derive(Deserialize)]
struct ToolError<'a> {
    #[serde(borrow)]
    message: Option<Text<'a>>,
}

/// The message of the error that an MCP call records.
fn error_message(error: Option<&RawValue>) -> Option<Cow<'_, str>> {
    let Text(message) = object::<ToolError<'_>>(error?)?.message?;
    Some(message)
}

fn is_error_result(result: Option<&RawValue>) -> bool {
    result
        .and_then(object::<ToolResult<'_>>)
        .is_some_and(|result| result.is_error())
}

/// The text of an MCP result that is an error.
fn error_result_texts(result: Option<&RawValue>) -> Vec<Cow<'_, str>> {
    result
        .and_then(object::<ToolResult<'_>>)
        .filter(ToolResult::is_error)
        .map(|result| {
            parts(result.content)
                .into_iter()
                .filter_map(|part| part.text.map(|Text(text)| text))
                .collect()
        })
        .unwrap_or_default()
}

/// What a patch printed: its errors, or else its summary.
fn patch_output<'a>(stdout: Option<Text<'a>>, stderr: Option<Text<'a>>) -> Vec<Cow<'a, str>> {
    stderr
        .filter(|Text(stderr)| !stderr.is_empty())
        .or(stdout)
        .map(|Text(text)| text)
        .into_iter()
        .collect()
}

impl OutcomeItem<'_> {
    fn failed(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|Text(status)| status == "failed" || status == "declined")
            || is_error_result(self.result)
    }
}

impl<'a> Event<'a> {
    fn outcome(self) -> Option<Outcome<'a>> {
        match self.kind?.0.as_ref() {
            "item_completed" => {
                let item = self.item.and_then(object::<OutcomeItem<'a>>)?;
                let failed = item.failed();
                let failures = match item.kind.as_ref().map(|Text(kind)| kind.as_ref()) {
                    Some("CommandExecution") => item
                        .aggregated_output
                        .map(|Text(output)| output)
                        .into_iter()
                        .collect(),
                    Some("FileChange") => patch_output(item.stdout, item.stderr),
                    Some("McpToolCall") => match error_message(item.error) {
                        Some(message) => vec![message],
                        None => error_result_texts(item.result),
                    },
                    _ => Vec::new(),
                };
                Some(Outcome {
                    id: item.id?.0,
                    failed,
                    failures,
                })
            }
            "patch_apply_end" => Some(Outcome {
                id: self.call_id?.0,
                failed: self.success.is_some_and(|success| success.get() == "false"),
                failures: patch_output(self.stdout, self.stderr),
            }),
            "mcp_tool_call_end" => {
                let result = self.result.and_then(object::<McpResult<'a>>);
                let failed = result
                    .as_ref()
                    .is_some_and(|result| result.err.is_some() || is_error_result(result.ok));
                let failures = match result {
                    Some(McpResult {
                        err: Some(error), ..
                    }) => string(error).into_iter().collect(),
                    Some(McpResult { ok, .. }) => error_result_texts(ok),
                    None => Vec::new(),
                };
                Some(Outcome {
                    id: self.call_id?.0,
                    failed,
                    failures,
                })
            }
            _ => None,
        }
    }
}

impl Reader {
    pub(super) fn line(
        &mut self,
        line: &str,
        visit: &mut impl FnMut(Row<'_>),
        inner: Option<&mut InnerVisitor<'_>>,
    ) {
        self.line_number += 1;
        if !line.trim_start().starts_with('{') || !unicode_escapes_are_paired(line) {
            return;
        }
        let Ok(line) = serde_json::from_str::<Line<'_>>(line) else {
            return;
        };
        match line.kind.0.as_ref() {
            "session_meta" => self.session_meta(line.payload),
            "response_item" => self.response_item(&line, inner.is_some(), visit),
            "event_msg" => {
                self.event(&line, visit);
                if let Some(inner) = inner {
                    inner::event(&line, self.line_number, &mut self.script_times, inner);
                }
            }
            "compacted" => {
                // Codex replaces the model's context with a new history, not
                // with a range of entries, so the mark keeps no entry.
                if let Some(Text(timestamp)) = &line.timestamp {
                    let ordinal = line.ordinal.unwrap_or(self.line_number);
                    let kind = EntryKind::Boundary(Boundary::Compaction { first_kept: None });
                    self.entry(ordinal, timestamp, kind, &[], visit);
                }
            }
            _ => {}
        }
    }

    fn response_item(&mut self, line: &Line<'_>, inner: bool, visit: &mut impl FnMut(Row<'_>)) {
        let (Some(Text(timestamp)), Some(item)) =
            (&line.timestamp, line.payload.and_then(object::<Item<'_>>))
        else {
            return;
        };
        let ordinal = line.ordinal.unwrap_or(self.line_number);
        let script = item
            .kind
            .as_ref()
            .is_some_and(|Text(kind)| kind == "custom_tool_call")
            && item.name.as_ref().is_some_and(|Text(name)| name == "exec");
        let read = match item_blocks(item) {
            Some(ItemRead::Blocks(entry_kind, pieces)) => {
                for piece in &pieces {
                    if let Some(Mark::Call { id, .. }) = &piece.tool {
                        self.pending.insert(
                            id.to_string(),
                            Pending {
                                script,
                                ..Pending::default()
                            },
                        );
                        if script {
                            self.scripts.push(id.to_string());
                            if inner {
                                self.script_times.called(id, ordinal, timestamp);
                            }
                        }
                    }
                }
                (entry_kind, pieces)
            }
            Some(ItemRead::Output {
                call_id,
                texts,
                script_failed,
            }) => {
                if let (true, Some(call_id)) = (inner, call_id.as_deref()) {
                    self.script_times.returned(call_id, timestamp);
                }
                let pending = call_id
                    .as_deref()
                    .and_then(|call_id| {
                        self.scripts.retain(|script| script != call_id);
                        self.pending.remove(call_id)
                    })
                    .unwrap_or_default();
                let error = pending.error || (pending.script && script_failed);
                let failures = pending.failures.into_iter().map(Cow::Owned);
                let pieces = texts
                    .into_iter()
                    .chain(failures)
                    .filter(|text| !text.is_empty())
                    .map(|text| Piece {
                        kind: Kind::ToolResult,
                        text,
                        tool: call_id
                            .clone()
                            .map(|call_id| Mark::Result { call_id, error }),
                    })
                    .collect();
                (EntryKind::Other, pieces)
            }
            None => return,
        };
        self.entry(ordinal, timestamp, read.0, &read.1, visit);
    }

    fn event(&mut self, line: &Line<'_>, visit: &mut impl FnMut(Row<'_>)) {
        let Some(event) = line.payload.and_then(object::<Event<'_>>) else {
            return;
        };
        if event
            .kind
            .as_ref()
            .is_some_and(|Text(kind)| kind == "task_complete")
        {
            if let (Some(Text(timestamp)), Some(message)) =
                (&line.timestamp, event.error.and_then(turn_error))
            {
                let ordinal = line.ordinal.unwrap_or(self.line_number);
                let piece = Piece {
                    kind: Kind::Error,
                    text: message,
                    tool: None,
                };
                self.entry(ordinal, timestamp, EntryKind::Other, &[piece], visit);
            }
            return;
        }
        let Some(outcome) = event.outcome() else {
            return;
        };
        if !outcome.failed {
            return;
        }
        let call = if self.pending.contains_key(outcome.id.as_ref()) {
            Some(outcome.id.as_ref())
        } else {
            self.scripts.last().map(String::as_str)
        };
        if let Some(pending) = call.and_then(|call| self.pending.get_mut(call)) {
            pending.error = true;
            if pending.script {
                pending
                    .failures
                    .extend(outcome.failures.into_iter().map(Cow::into_owned));
            }
        }
    }

    fn entry(
        &mut self,
        ordinal: u64,
        timestamp: &str,
        entry_kind: EntryKind<'_>,
        pieces: &[Piece<'_>],
        visit: &mut impl FnMut(Row<'_>),
    ) {
        if pieces.is_empty() && !matches!(entry_kind, EntryKind::Boundary(_)) {
            return;
        }
        let id = ordinal.to_string();
        visit(Row::Entry(Entry {
            id: &id,
            parent_id: self.previous.as_deref(),
            timestamp,
            kind: entry_kind,
        }));
        for (piece, ordinal) in pieces.iter().zip(1u32..) {
            visit(Row::Block(Block {
                entry_id: &id,
                timestamp,
                ordinal,
                kind: piece.kind,
                text: &piece.text,
                tool: piece.tool.as_ref().map(Mark::tool),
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
