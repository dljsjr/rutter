use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::error::{Error, UsageError};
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

pub fn reference(name: &str) -> Result<Reference, UsageError> {
    REFERENCES
        .into_iter()
        .find(|reference| reference.name == name)
        .ok_or_else(|| UsageError::UnknownReference {
            name: name.to_owned(),
            valid: names().map(str::to_owned).collect(),
        })
}

fn files() -> impl Iterator<Item = (String, &'static str)> {
    std::iter::once(("SKILL.md".to_owned(), SKILL)).chain(
        REFERENCES
            .iter()
            .map(|reference| (format!("references/{}.md", reference.name), reference.text)),
    )
}

const MANIFEST: &str = ".rutter-skill.json";

fn file_hash(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: String,
    files: BTreeMap<String, String>,
}

impl Manifest {
    fn parse(bytes: &[u8]) -> Option<Self> {
        if !bytes.trim_ascii_start().starts_with(b"{") {
            return None;
        }
        let manifest: Self = serde_json::from_slice(bytes).ok()?;
        manifest
            .files
            .iter()
            .all(|(path, hash)| {
                path != MANIFEST
                    && !path.contains('\\')
                    && Path::new(path).is_relative()
                    && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
                    && hash.len() == 16
                    && hash
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            })
            .then_some(manifest)
    }

    fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            files: files()
                .map(|(path, text)| (path, file_hash(text.as_bytes())))
                .collect(),
        }
    }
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

fn read_error(path: &Path, source: io::Error) -> Error {
    Error::Read {
        path: path.to_path_buf(),
        source,
    }
}

fn holds_files<T>(
    destination: &Path,
    expected: &BTreeMap<String, T>,
    matches: impl Fn(&[u8], &T) -> bool,
) -> Result<bool, Error> {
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
            if relative == Path::new(MANIFEST) {
                continue;
            }
            let Some(components) = relative
                .iter()
                .map(|part| part.to_str())
                .collect::<Option<Vec<_>>>()
            else {
                return Ok(false);
            };
            let Some(content) = expected.get(&components.join("/")) else {
                return Ok(false);
            };
            let path = entry.path();
            if !file_type.is_file()
                || !matches(
                    &fs::read(&path).map_err(|error| read_error(&path, error))?,
                    content,
                )
            {
                return Ok(false);
            }
            found += 1;
        }
    }
    Ok(found == expected.len())
}

fn read_manifest(destination: &Path) -> Option<Vec<u8>> {
    let path = destination.join(MANIFEST);
    if fs::symlink_metadata(&path).ok()?.is_file() {
        fs::read(path).ok()
    } else {
        None
    }
}

fn holds_binary(destination: &Path) -> Result<bool, Error> {
    holds_files(destination, &files().collect(), |bytes, text| {
        bytes == text.as_bytes()
    })
}

fn existing_outcome(destination: &Path, current: &[u8]) -> Result<Option<Outcome>, Error> {
    let bytes = read_manifest(destination);
    if bytes.as_deref() == Some(current) && holds_binary(destination)? {
        return Ok(Some(Outcome::Unchanged));
    }
    let manifest = bytes.as_deref().and_then(Manifest::parse);
    let unmodified = match manifest {
        Some(manifest) => holds_files(destination, &manifest.files, |bytes, hash| {
            file_hash(bytes) == *hash
        })?,
        None => holds_binary(destination)?,
    };
    Ok(unmodified.then_some(Outcome::Updated))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Installed,
    Replaced,
    Unchanged,
    Updated,
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Installed => "installed",
            Self::Replaced => "replaced",
            Self::Unchanged => "unchanged",
            Self::Updated => "updated",
        })
    }
}

impl serde::Serialize for Outcome {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

fn write_files(destination: &Path, manifest: &[u8]) -> Result<(), Error> {
    for (relative, bytes) in files()
        .map(|(path, text)| (path, text.as_bytes()))
        .chain(std::iter::once((MANIFEST.to_owned(), manifest)))
    {
        let path = destination.join(relative);
        let write_error = |source| Error::Write {
            path: path.clone(),
            source,
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(write_error)?;
        }
        fs::write(&path, bytes).map_err(write_error)?;
    }
    Ok(())
}

struct Step<'a> {
    destination: &'a Path,
    existing: Option<fs::Metadata>,
    outcome: Outcome,
}

fn plan<'a>(destination: &'a Path, force: bool, manifest: &[u8]) -> Result<Step<'a>, Error> {
    let existing = match fs::symlink_metadata(destination) {
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(read_error(destination, error)),
    };
    let outcome = if existing.is_none() {
        Some(Outcome::Installed)
    } else if destination.is_dir() {
        existing_outcome(destination, manifest)?
    } else {
        None
    };
    let outcome = match outcome {
        Some(outcome) => outcome,
        None if force => Outcome::Replaced,
        None => {
            return Err(Error::HoldsOtherFiles {
                destination: destination.to_path_buf(),
            });
        }
    };
    Ok(Step {
        destination,
        existing,
        outcome,
    })
}

fn apply(step: &Step<'_>, manifest: &[u8]) -> Result<(), Error> {
    let destination = step.destination;
    if let (Outcome::Updated | Outcome::Replaced, Some(existing)) = (step.outcome, &step.existing) {
        let removed = if existing.is_dir() {
            fs::remove_dir_all(destination)
        } else {
            fs::remove_file(destination)
        };
        removed.map_err(|source| Error::Remove {
            path: destination.to_path_buf(),
            source,
        })?;
    }
    if step.outcome != Outcome::Unchanged {
        write_files(destination, manifest)?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Installation {
    pub destination: PathBuf,
    pub outcome: Outcome,
}

pub fn install(destinations: &[PathBuf], force: bool) -> Result<Vec<Installation>, Error> {
    let manifest = serde_json::to_vec(&Manifest::current())?;
    let steps = destinations
        .iter()
        .map(|destination| plan(destination, force, &manifest))
        .collect::<Result<Vec<_>, _>>()?;
    let mut installations = Vec::new();
    for step in &steps {
        apply(step, &manifest)?;
        installations.push(Installation {
            destination: step.destination.to_path_buf(),
            outcome: step.outcome,
        });
    }
    Ok(installations)
}

pub fn render_document(
    format: crate::format::Format,
    installations: &[Installation],
) -> Result<String, Error> {
    #[derive(serde::Serialize)]
    struct Report<'a> {
        installations: &'a [Installation],
    }
    crate::format::render(format, 1, &Report { installations }, |report| {
        render(report.installations)
    })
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
