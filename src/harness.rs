pub mod claude_code;
pub mod pi;

use clap::ValueEnum;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::scope::Location;

pub type Environment<'a> = dyn Fn(&str) -> Option<OsString> + 'a;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    Pi,
    ClaudeCode,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ActiveCaller {
    pub ids: Vec<String>,
    pub file: Option<PathBuf>,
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

    /// Defines three shared SQL common table expressions over `files`:
    ///
    /// - `entries(filename, id, parent_id, timestamp, role)`: one row per entry.
    ///   `id` is unique within the file. A root has no `parent_id`. `role` is
    ///   `user` or `assistant` for counted messages and null otherwise.
    /// - `blocks(filename, id, timestamp, ordinal, kind, text)`: one row per
    ///   nonempty text block. `id` and `timestamp` come from the entry.
    ///   `ordinal` orders its blocks, and `kind` names a [`crate::block::Kind`].
    /// - `sessions(filename, started, cwd, name)`: one row per file with entries.
    ///   `started` and `cwd` are required. `name` is null when absent or empty.
    ///
    /// All columns except the integer `ordinal` are text. `filename` matches
    /// the input path. `timestamp` and `started` use 24-character UTC timestamps.
    /// Commands apply time filters and leave the `src_` prefix for adapter queries.
    pub fn tables(self, files: &str) -> String {
        match self {
            Self::Pi => pi::tables(files),
            Self::ClaudeCode => claude_code::tables(files),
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
                    if character.is_ascii_alphanumeric() {
                        character
                    } else {
                        '-'
                    }
                })
                .collect(),
        }
    }
}
