pub mod claude_code;
mod codex;
mod json;
mod pi;

use clap::ValueEnum;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::block::Kind;
use crate::error::Error;
use crate::scope::{Location, SessionFile};

pub type Environment<'a> = dyn Fn(&str) -> Option<OsString> + 'a;
type InnerVisitor<'a> = dyn FnMut(InnerCall<'_>) + 'a;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    Pi,
    ClaudeCode,
    Codex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary<'a> {
    Compaction { first_kept: Option<&'a str> },
    BranchSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind<'a> {
    Message(Role),
    Boundary(Boundary<'a>),
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub id: &'a str,
    pub parent_id: Option<&'a str>,
    pub timestamp: &'a str,
    pub kind: EntryKind<'a>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block<'a> {
    pub entry_id: &'a str,
    pub timestamp: &'a str,
    pub ordinal: u32,
    pub kind: Kind,
    pub text: &'a str,
    pub tool: Option<Tool<'a>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool<'a> {
    Call { id: &'a str, name: &'a str },
    Result { call_id: &'a str, error: bool },
}

#[derive(Debug, PartialEq, Eq)]
pub struct InnerCall<'a> {
    pub record_id: &'a str,
    pub call_id: &'a str,
    pub timestamp: &'a str,
    pub tool: &'a str,
    pub parent: Option<InnerParent<'a>>,
    pub outcome: InnerOutcome,
    pub arguments: InnerArguments<'a>,
    pub result: Option<&'a str>,
    pub failure: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct InnerParent<'a> {
    pub call_id: &'a str,
    pub entry_id: &'a str,
    pub attribution: ParentAttribution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentAttribution {
    Recorded,
    Inferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InnerOutcome {
    Ok,
    Error,
    Unfinished,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InnerArguments<'a> {
    Recorded(&'a str),
    Omitted { bytes: u64 },
    Missing,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Row<'a> {
    Entry(Entry<'a>),
    Block(Block<'a>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct SessionRow {
    pub started: String,
    pub cwd: String,
    pub name: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileRead {
    Missing,
    Read { session: Option<SessionRow> },
}

/// How the files of a source are found.
#[derive(Debug, PartialEq, Eq)]
pub enum Listing {
    /// A root has one folder for each project, and nested sessions lie below their session.
    ProjectFolders,
    /// Every session file of the source, nested sessions included.
    Files(Vec<SessionFile>),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ActiveCaller {
    pub ids: Vec<String>,
    pub file: Option<PathBuf>,
}

fn open(path: &Path) -> io::Result<Box<dyn BufRead>> {
    let file = File::open(path)?;
    if path.extension().is_some_and(|extension| extension == "zst") {
        let decoder = ruzstd::decoding::StreamingDecoder::new(BufReader::new(file))
            .map_err(io::Error::other)?;
        Ok(Box::new(BufReader::new(decoder)))
    } else {
        Ok(Box::new(BufReader::new(file)))
    }
}

fn read_lines(path: &Path, mut visit: impl FnMut(&str)) -> Result<bool, Error> {
    let read_error = |source| Error::Read {
        path: path.to_path_buf(),
        source,
    };
    let mut reader = match open(path) {
        Ok(reader) => reader,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(read_error(error)),
    };
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).map_err(read_error)? != 0 {
        if let Ok(text) = std::str::from_utf8(&line) {
            visit(text);
        }
        line.clear();
    }
    Ok(true)
}

impl serde::Serialize for Harness {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl std::fmt::Display for Harness {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Pi => "pi",
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
        })
    }
}

impl Harness {
    /// Read the calls that ran inside tool scripts, when the harness recorded them.
    pub fn read_inner(
        self,
        path: &Path,
        mut visit: impl FnMut(InnerCall<'_>),
    ) -> Result<FileRead, Error> {
        self.read_file(path, &mut |_| {}, Some(&mut visit))
    }

    pub fn read(self, path: &Path, mut visit: impl FnMut(Row<'_>)) -> Result<FileRead, Error> {
        self.read_file(path, &mut visit, None)
    }

    fn read_file(
        self,
        path: &Path,
        visit: &mut impl FnMut(Row<'_>),
        mut inner: Option<&mut InnerVisitor<'_>>,
    ) -> Result<FileRead, Error> {
        match self {
            Self::Pi => {
                let mut reader = pi::Reader::default();
                if !read_lines(path, |line| reader.line(line, visit, inner.as_deref_mut()))? {
                    return Ok(FileRead::Missing);
                }
                Ok(FileRead::Read {
                    session: reader.finish(visit),
                })
            }
            Self::ClaudeCode => {
                let mut reader = claude_code::Reader::default();
                if !read_lines(path, |line| reader.line(line, visit))? {
                    return Ok(FileRead::Missing);
                }
                Ok(FileRead::Read {
                    session: reader.finish(visit),
                })
            }
            Self::Codex => {
                let mut reader = codex::Reader::default();
                if !read_lines(path, |line| reader.line(line, visit, inner.as_deref_mut()))? {
                    return Ok(FileRead::Missing);
                }
                Ok(FileRead::Read {
                    session: reader.finish(visit),
                })
            }
        }
    }

    pub fn listing(self, location: &Location) -> Result<Listing, Error> {
        match self {
            Self::Pi | Self::ClaudeCode => Ok(Listing::ProjectFolders),
            Self::Codex => codex::list(location).map(Listing::Files),
        }
    }

    pub fn starts_session(self, first_line: &str) -> bool {
        let object =
            || serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(first_line).ok();
        match self {
            Self::Pi => object().is_some_and(|object| {
                object.get("type").and_then(serde_json::Value::as_str) == Some("session")
            }),
            Self::ClaudeCode => object().is_some_and(|object| object.contains_key("sessionId")),
            Self::Codex => codex::starts_session(first_line),
        }
    }

    pub fn detect(env: &Environment<'_>) -> Self {
        let set = |variable| env(variable).filter(|value| !value.is_empty());
        match set("AI_AGENT").as_deref().map(|value| value.to_str()) {
            Some(Some(value)) if value.starts_with("claude-code") => Self::ClaudeCode,
            Some(Some(value)) if value.starts_with("codex") => Self::Codex,
            None if set("CODEX_THREAD_ID").is_some() => Self::Codex,
            _ => Self::Pi,
        }
    }

    pub fn active_caller(self, env: &Environment<'_>) -> ActiveCaller {
        let variable = |name| {
            env(name)
                .and_then(|value| value.into_string().ok())
                .filter(|value| !value.is_empty())
        };
        match self {
            Self::Pi => ActiveCaller {
                ids: variable("PI_SESSION_ID").into_iter().collect(),
                file: pi::caller_file(env),
            },
            Self::ClaudeCode => ActiveCaller {
                ids: variable("CLAUDE_CODE_SESSION_ID").into_iter().collect(),
                file: None,
            },
            Self::Codex => ActiveCaller {
                ids: codex::caller(variable("CODEX_THREAD_ID"), variable("CODEX_SESSION_ID"))
                    .into_iter()
                    .collect(),
                file: None,
            },
        }
    }

    /// Whether the active session with this id takes the file out of the selection.
    pub fn covers(self, active: &str, file: &SessionFile) -> bool {
        match self {
            Self::Pi | Self::ClaudeCode => {
                file.session_id == active || file.parent.as_deref() == Some(active)
            }
            Self::Codex => codex::covers(active, file),
        }
    }

    pub fn default_location(self, env: &Environment<'_>) -> Location {
        let home = env("HOME").map(PathBuf::from).unwrap_or_default();
        let store_path = |variable| {
            let path = PathBuf::from(env(variable).filter(|value| !value.is_empty())?);
            Some(match path.strip_prefix("~") {
                Ok(relative) => home.join(relative),
                Err(_) => path,
            })
        };
        match self {
            Self::Pi => {
                if let Some(path) = store_path("PI_CODING_AGENT_SESSION_DIR") {
                    Location::SessionDir(path)
                } else if let Some(path) = store_path("PI_CODING_AGENT_DIR") {
                    Location::Root(path.join("sessions"))
                } else if env("AI_AGENT").is_some_and(|value| value == "sandpiper") {
                    Location::Root(home.join(".sandpiper/agent/sessions"))
                } else {
                    Location::Root(home.join(".pi/agent/sessions"))
                }
            }
            Self::ClaudeCode => Location::Root(home.join(".claude/projects")),
            Self::Codex => {
                Location::Root(store_path("CODEX_HOME").unwrap_or_else(|| home.join(".codex")))
            }
        }
    }

    pub fn session_id(self, stem: &str) -> String {
        match self {
            Self::Pi => stem.split_once('_').map_or(stem, |(_, id)| id).to_owned(),
            Self::ClaudeCode => stem.to_owned(),
            Self::Codex => codex::session_id(stem).to_owned(),
        }
    }

    pub fn project_dir(self, absolute: &str) -> String {
        self.encode_project_dir(absolute, false)
    }

    pub fn project_dir_pattern(self, absolute: &str) -> String {
        self.encode_project_dir(absolute, true)
    }

    fn encode_project_dir(self, absolute: &str, keep_wildcards: bool) -> String {
        match self {
            Self::Pi => format!(
                "--{}--",
                absolute
                    .strip_prefix('/')
                    .unwrap_or(absolute)
                    .replace(['/', '\\', ':'], "-")
            ),
            Self::ClaudeCode => absolute
                .chars()
                .map(|character| {
                    if character.is_ascii_alphanumeric()
                        || (keep_wildcards && matches!(character, '*' | '?'))
                    {
                        character
                    } else {
                        '-'
                    }
                })
                .collect(),
            Self::Codex => absolute.to_owned(),
        }
    }
}
