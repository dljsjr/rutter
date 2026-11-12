pub mod claude_code;
pub mod pi;

use clap::ValueEnum;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Harness {
    Pi,
    ClaudeCode,
}

impl Harness {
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
