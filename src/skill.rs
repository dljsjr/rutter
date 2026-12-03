use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::harness::{Environment, Harness};

pub const SKILL: &str = include_str!("../skills/rutter/SKILL.md");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference {
    pub name: &'static str,
    pub text: &'static str,
}

macro_rules! reference {
    ($name:literal) => {
        Reference {
            name: $name,
            text: include_str!(concat!("../skills/rutter/references/", $name, ".md")),
        }
    };
}

pub const REFERENCES: [Reference; 3] = [
    reference!("claude-code"),
    reference!("codex"),
    reference!("pi"),
];

pub const FOLDER: &str = "rutter";

fn names() -> impl Iterator<Item = &'static str> {
    REFERENCES.iter().map(|reference| reference.name)
}

pub fn reference_names() -> String {
    names().map(|name| format!("{name}\n")).collect()
}

pub fn reference(name: &str) -> Result<Reference, String> {
    REFERENCES
        .into_iter()
        .find(|reference| reference.name == name)
        .ok_or_else(|| {
            let names: Vec<_> = names().collect();
            format!(
                "unknown reference '{name}'; valid names: {}",
                names.join(", ")
            )
        })
}

fn files() -> impl Iterator<Item = (PathBuf, &'static str)> {
    std::iter::once((PathBuf::from("SKILL.md"), SKILL)).chain(REFERENCES.iter().map(|reference| {
        (
            Path::new("references").join(format!("{}.md", reference.name)),
            reference.text,
        )
    }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Agent {
    Agents,
    ClaudeCode,
}

impl Agent {
    pub fn caller(env: &Environment<'_>) -> Self {
        match Harness::detect(env) {
            Harness::ClaudeCode => Self::ClaudeCode,
            Harness::Pi | Harness::Codex => Self::Agents,
        }
    }

    pub fn skills_folder(self) -> &'static Path {
        Path::new(match self {
            Self::Agents => ".agents/skills",
            Self::ClaudeCode => ".claude/skills",
        })
    }
}

pub fn project_root(cwd: &Path) -> &Path {
    cwd.ancestors()
        .find(|directory| {
            [".git", ".jj"]
                .iter()
                .any(|marker| directory.join(marker).exists())
        })
        .unwrap_or(cwd)
}

fn read_error(path: &Path, error: io::Error) -> anyhow::Error {
    anyhow::anyhow!("cannot read {}: {error}", path.display())
}

fn holds_skill(destination: &Path) -> anyhow::Result<bool> {
    let expected: BTreeMap<PathBuf, &str> = files().collect();
    let mut found = 0;
    let mut directories = vec![PathBuf::new()];
    while let Some(relative) = directories.pop() {
        let directory = destination.join(&relative);
        for entry in fs::read_dir(&directory).map_err(|error| read_error(&directory, error))? {
            let entry = entry.map_err(|error| read_error(&directory, error))?;
            let file_type = entry
                .file_type()
                .map_err(|error| read_error(&entry.path(), error))?;
            let relative = relative.join(entry.file_name());
            if file_type.is_dir() {
                directories.push(relative);
                continue;
            }
            let Some(text) = expected.get(&relative) else {
                return Ok(false);
            };
            let path = entry.path();
            if !file_type.is_file()
                || fs::read(&path).map_err(|error| read_error(&path, error))? != text.as_bytes()
            {
                return Ok(false);
            }
            found += 1;
        }
    }
    Ok(found == expected.len())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    Replaced,
    Unchanged,
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Installed => "installed",
            Self::Replaced => "replaced",
            Self::Unchanged => "unchanged",
        })
    }
}

fn write_files(destination: &Path) -> anyhow::Result<()> {
    for (relative, text) in files() {
        let path = destination.join(relative);
        let write_error = |error| anyhow::anyhow!("cannot write {}: {error}", path.display());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(write_error)?;
        }
        fs::write(&path, text).map_err(write_error)?;
    }
    Ok(())
}

struct Step<'a> {
    destination: &'a Path,
    existing: Option<fs::Metadata>,
    outcome: Outcome,
}

fn plan(destination: &Path, force: bool) -> anyhow::Result<Step<'_>> {
    let existing = match fs::symlink_metadata(destination) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(read_error(destination, error)),
    };
    let outcome = match &existing {
        None => Outcome::Installed,
        Some(_) if destination.is_dir() && holds_skill(destination)? => Outcome::Unchanged,
        Some(_) if force => Outcome::Replaced,
        Some(_) => anyhow::bail!(
            "{} holds other files; give --force to replace them",
            destination.display()
        ),
    };
    Ok(Step {
        destination,
        existing,
        outcome,
    })
}

fn apply(step: &Step<'_>) -> anyhow::Result<()> {
    let destination = step.destination;
    if let (Outcome::Replaced, Some(existing)) = (step.outcome, &step.existing) {
        let removed = if existing.is_dir() {
            fs::remove_dir_all(destination)
        } else {
            fs::remove_file(destination)
        };
        removed
            .map_err(|error| anyhow::anyhow!("cannot remove {}: {error}", destination.display()))?;
    }
    if step.outcome != Outcome::Unchanged {
        write_files(destination)?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub destination: PathBuf,
    pub outcome: Outcome,
}

pub fn install(destinations: &[PathBuf], force: bool) -> anyhow::Result<Vec<Installation>> {
    let steps = destinations
        .iter()
        .map(|destination| plan(destination, force))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut installations = Vec::new();
    for step in &steps {
        apply(step)?;
        installations.push(Installation {
            destination: step.destination.to_path_buf(),
            outcome: step.outcome,
        });
    }
    Ok(installations)
}

pub fn render(installations: &[Installation]) -> String {
    installations
        .iter()
        .map(|installation| {
            format!(
                "{}: {}\n",
                installation.destination.display(),
                installation.outcome
            )
        })
        .collect()
}
