pub mod claude_code;
mod json;
pub mod pi;

use clap::ValueEnum;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::block::Kind;
use crate::scope::Location;

pub type Environment<'a> = dyn Fn(&str) -> Option<OsString> + 'a;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    Pi,
    ClaudeCode,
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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ActiveCaller {
    pub ids: Vec<String>,
    pub file: Option<PathBuf>,
}

fn read_lines(path: &Path, mut visit: impl FnMut(&str)) -> anyhow::Result<bool> {
    let read_error = |error| anyhow::anyhow!("cannot read {}: {error}", path.display());
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(read_error(error)),
    };
    let mut reader = BufReader::new(file);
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
        })
    }
}

impl Harness {
    pub fn read(self, path: &Path, mut visit: impl FnMut(Row<'_>)) -> anyhow::Result<FileRead> {
        match self {
            Self::Pi => {
                let mut reader = pi::Reader::default();
                if !read_lines(path, |line| reader.line(line, &mut visit))? {
                    return Ok(FileRead::Missing);
                }
                Ok(FileRead::Read {
                    session: reader.finish(&mut visit),
                })
            }
            Self::ClaudeCode => {
                let mut reader = claude_code::Reader::default();
                if !read_lines(path, |line| reader.line(line, &mut visit))? {
                    return Ok(FileRead::Missing);
                }
                Ok(FileRead::Read {
                    session: reader.finish(&mut visit),
                })
            }
        }
    }

    pub fn starts_session(self, first_line: &str) -> bool {
        let Ok(object) =
            serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(first_line)
        else {
            return false;
        };
        match self {
            Self::Pi => object.get("type").and_then(serde_json::Value::as_str) == Some("session"),
            Self::ClaudeCode => object.contains_key("sessionId"),
        }
    }

    pub fn detect(env: &Environment<'_>) -> Self {
        match env("AI_AGENT").as_deref().and_then(|value| value.to_str()) {
            Some(value) if value.starts_with("claude-code") => Self::ClaudeCode,
            _ => Self::Pi,
        }
    }

    pub fn active_caller(self, env: &Environment<'_>) -> anyhow::Result<ActiveCaller> {
        let variable = match self {
            Self::Pi => "PI_SESSION_ID",
            Self::ClaudeCode => "CLAUDE_CODE_SESSION_ID",
        };
        let mut ids: Vec<_> = env(variable)
            .and_then(|value| value.into_string().ok())
            .into_iter()
            .collect();
        let pi_file = pi::caller_file(env);
        let file = match self {
            Self::Pi => pi_file,
            Self::ClaudeCode => {
                if let Some(path) = pi_file {
                    ids.extend(pi::linked_claude_code_sessions(&path).map_err(|error| {
                        anyhow::anyhow!(
                            "cannot read the active session file {}: {error}",
                            path.display()
                        )
                    })?);
                }
                None
            }
        };
        ids.retain(|id| !id.is_empty());
        Ok(ActiveCaller { ids, file })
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
        }
    }

    pub fn session_id(self, stem: &str) -> String {
        match self {
            Self::Pi => stem.split_once('_').map_or(stem, |(_, id)| id).to_owned(),
            Self::ClaudeCode => stem.to_owned(),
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
        }
    }
}
