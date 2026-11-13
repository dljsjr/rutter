pub mod claude_code;
pub mod pi;

use clap::ValueEnum;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    Pi,
    ClaudeCode,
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

    pub fn detect(ai_agent: Option<&str>) -> Self {
        match ai_agent {
            Some(value) if value.starts_with("claude-code") => Self::ClaudeCode,
            _ => Self::Pi,
        }
    }

    pub fn tables(self, files: &str) -> String {
        match self {
            Self::Pi => pi::tables(files),
            Self::ClaudeCode => claude_code::tables(files),
        }
    }

    pub fn active_variable(self) -> &'static str {
        match self {
            Self::Pi => "SANDPIPER_SESSION_ID",
            Self::ClaudeCode => "CLAUDE_CODE_SESSION_ID",
        }
    }

    pub fn default_root(self, home: &Path) -> PathBuf {
        match self {
            Self::Pi => home.join(".sandpiper/agent/sessions"),
            Self::ClaudeCode => home.join(".claude/projects"),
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
