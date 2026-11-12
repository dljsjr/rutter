use crate::harness::Harness;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFile {
    pub path: PathBuf,
    pub session_id: String,
    pub project_dir: Option<String>,
}

fn read_dir_or_empty(path: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    entries
        .map(|entry| entry.map(|entry| entry.path()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    Root(PathBuf),
    SessionDir(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub harness: Harness,
    pub location: Location,
}

impl Source {
    pub fn path(&self) -> &Path {
        match &self.location {
            Location::Root(path) | Location::SessionDir(path) => path,
        }
    }
}

fn session_files(
    harness: Harness,
    directory: &Path,
    project_dir: Option<&str>,
) -> anyhow::Result<Vec<SessionFile>> {
    let mut files = Vec::new();
    for path in read_dir_or_empty(directory)? {
        if path
            .extension()
            .is_none_or(|extension| extension != "jsonl")
            || !path.is_file()
        {
            continue;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let session_id = harness.session_id(&stem);
        files.push(SessionFile {
            path,
            session_id,
            project_dir: project_dir.map(str::to_owned),
        });
    }
    Ok(files)
}

pub fn list(source: &Source) -> anyhow::Result<Vec<SessionFile>> {
    let mut files = match &source.location {
        Location::SessionDir(directory) => session_files(source.harness, directory, None)?,
        Location::Root(root) => {
            let mut files = Vec::new();
            for directory in read_dir_or_empty(root)? {
                if !directory.is_dir() {
                    continue;
                }
                let project_dir = directory
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                files.extend(session_files(
                    source.harness,
                    &directory,
                    Some(&project_dir),
                )?);
            }
            files
        }
    };
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub fn discover(source: &Source) -> anyhow::Result<Vec<SessionFile>> {
    let files = list(source)?;
    if files.is_empty() {
        anyhow::bail!("no session files under {}", source.path().display());
    }
    Ok(files)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: PathBuf,
    pub dir_name: String,
}

impl Project {
    pub fn resolve(harness: Harness, path: &Path, cwd: &Path) -> Project {
        let joined = cwd.join(path);
        let mut parts: Vec<String> = Vec::new();
        for component in joined.components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::ParentDir => {
                    parts.pop();
                }
                Component::Prefix(_) | Component::RootDir | Component::CurDir => {}
            }
        }
        let relative = parts.join("/");
        let absolute = format!("/{relative}");
        let dir_name = harness.project_dir(&absolute);
        Project {
            path: PathBuf::from(absolute),
            dir_name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    All,
    Project(Project),
    Session(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub target: Target,
    pub active: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub files: Vec<SessionFile>,
    pub active_excluded: bool,
}

pub fn select(files: Vec<SessionFile>, scope: &Scope) -> anyhow::Result<Selection> {
    let chosen: Vec<SessionFile> = match &scope.target {
        Target::All => files,
        Target::Project(project) => files
            .into_iter()
            .filter(|file| file.project_dir.as_deref() == Some(project.dir_name.as_str()))
            .collect(),
        Target::Session(id) => {
            let chosen: Vec<SessionFile> = files
                .into_iter()
                .filter(|file| &file.session_id == id)
                .collect();
            if chosen.is_empty() {
                anyhow::bail!("session {id} not found");
            }
            return Ok(Selection {
                files: chosen,
                active_excluded: false,
            });
        }
    };
    let Some(active) = &scope.active else {
        return Ok(Selection {
            files: chosen,
            active_excluded: false,
        });
    };
    let before = chosen.len();
    let files: Vec<SessionFile> = chosen
        .into_iter()
        .filter(|file| &file.session_id != active)
        .collect();
    Ok(Selection {
        active_excluded: files.len() < before,
        files,
    })
}

pub struct FileList<'a> {
    session_ids: HashMap<&'a str, &'a str>,
    sql: String,
}

impl<'a> FileList<'a> {
    pub fn new(files: &'a [SessionFile]) -> anyhow::Result<Self> {
        let paths: Vec<(&str, &str)> = files
            .iter()
            .map(|file| {
                file.path
                    .to_str()
                    .map(|path| (path, file.session_id.as_str()))
                    .ok_or_else(|| {
                        anyhow::anyhow!("session file is not valid UTF-8: {}", file.path.display())
                    })
            })
            .collect::<anyhow::Result<_>>()?;
        let quoted: Vec<String> = paths
            .iter()
            .map(|(path, _)| format!("'{}'", path.replace('\'', "''")))
            .collect();
        Ok(Self {
            session_ids: paths.into_iter().collect(),
            sql: format!("[{}]", quoted.join(", ")),
        })
    }

    pub fn sql(&self) -> &str {
        &self.sql
    }

    pub fn session_id(&self, filename: &str) -> anyhow::Result<String> {
        self.session_ids
            .get(filename)
            .map(|id| (*id).to_owned())
            .ok_or_else(|| anyhow::anyhow!("duckdb returned unknown file {filename}"))
    }
}
