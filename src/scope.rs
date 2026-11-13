use crate::harness::Harness;
use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFile {
    pub path: PathBuf,
    pub session_id: String,
    pub project_dir: Option<String>,
    pub parent: Option<String>,
}

fn read_or_missing<T>(result: io::Result<T>, path: &Path) -> anyhow::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(anyhow::anyhow!("cannot read {}: {error}", path.display())),
    }
}

fn read_dir_or_empty(path: &Path) -> anyhow::Result<Vec<fs::DirEntry>> {
    let Some(entries) = read_or_missing(fs::read_dir(path), path)? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in entries {
        if let Some(entry) = read_or_missing(entry, path)? {
            found.push(entry);
        }
    }
    Ok(found)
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
    let entries = read_dir_or_empty(directory)?;
    for entry in &entries {
        let path = entry.path();
        if path
            .extension()
            .is_none_or(|extension| extension != "jsonl")
        {
            continue;
        }
        if !read_or_missing(fs::metadata(&path), &path)?.is_some_and(|metadata| metadata.is_file())
        {
            continue;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let session_id = harness.session_id(&stem);
        files.push(SessionFile {
            path,
            session_id,
            project_dir: project_dir.map(str::to_owned),
            parent: None,
        });
    }
    Ok(files)
}

fn nested_files(harness: Harness, parent: &SessionFile) -> anyhow::Result<Vec<SessionFile>> {
    let directory = parent.path.with_extension("");
    let mut files = Vec::new();
    let mut directories = vec![directory.clone()];
    while let Some(current) = directories.pop() {
        for entry in read_dir_or_empty(&current)? {
            let path = entry.path();
            let Some(file_type) = read_or_missing(entry.file_type(), &path)? else {
                continue;
            };
            if file_type.is_dir() {
                directories.push(path);
                continue;
            }
            if path
                .extension()
                .is_none_or(|extension| extension != "jsonl")
            {
                continue;
            }
            if !read_or_missing(fs::metadata(&path), &path)?
                .is_some_and(|metadata| metadata.is_file())
            {
                continue;
            }
            let mut first_line = String::new();
            let Some(file) = read_or_missing(fs::File::open(&path), &path)? else {
                continue;
            };
            let read = io::BufReader::new(file).read_line(&mut first_line);
            if read
                .as_ref()
                .is_err_and(|error| error.kind() == io::ErrorKind::InvalidData)
            {
                continue;
            }
            if read_or_missing(read, &path)?.is_none() || !harness.starts_session(&first_line) {
                continue;
            }
            let relative = path.strip_prefix(&directory)?.with_extension("");
            let relative = relative
                .iter()
                .map(|part| part.to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            files.push(SessionFile {
                path,
                session_id: format!("{}/{}", parent.session_id, relative),
                project_dir: parent.project_dir.clone(),
                parent: Some(parent.session_id.clone()),
            });
        }
    }
    Ok(files)
}

pub fn list(source: &Source) -> anyhow::Result<Vec<SessionFile>> {
    let mut files = match &source.location {
        Location::SessionDir(directory) => session_files(source.harness, directory, None)?,
        Location::Root(root) => {
            let mut files = Vec::new();
            for entry in read_dir_or_empty(root)? {
                let directory = entry.path();
                if !read_or_missing(fs::metadata(&directory), &directory)?
                    .is_some_and(|metadata| metadata.is_dir())
                {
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

pub fn list_nested(source: &Source) -> anyhow::Result<Vec<SessionFile>> {
    let mut files = list(source)?;
    let mut nested = Vec::new();
    for parent in &files {
        let directory = parent.path.with_extension("");
        if read_or_missing(fs::symlink_metadata(&directory), &directory)?
            .is_some_and(|metadata| metadata.is_dir())
        {
            nested.extend(nested_files(source.harness, parent)?);
        }
    }
    files.extend(nested);
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub fn discover(source: &Source) -> anyhow::Result<Vec<SessionFile>> {
    require_files(source, list(source)?)
}

pub fn discover_nested(source: &Source) -> anyhow::Result<Vec<SessionFile>> {
    require_files(source, list_nested(source)?)
}

fn require_files(source: &Source, files: Vec<SessionFile>) -> anyhow::Result<Vec<SessionFile>> {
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
    pub active: Vec<String>,
    pub active_file: Option<PathBuf>,
    pub nested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub files: Vec<SessionFile>,
    pub active_excluded: bool,
}

pub fn select(files: Vec<SessionFile>, scope: &Scope) -> anyhow::Result<Selection> {
    let chosen: Vec<SessionFile> = match &scope.target {
        Target::All => files
            .into_iter()
            .filter(|file| scope.nested || file.parent.is_none())
            .collect(),
        Target::Project(project) => files
            .into_iter()
            .filter(|file| {
                (scope.nested || file.parent.is_none())
                    && file.project_dir.as_deref() == Some(project.dir_name.as_str())
            })
            .collect(),
        Target::Session(id) => {
            let chosen: Vec<SessionFile> = files
                .into_iter()
                .filter(|file| {
                    &file.session_id == id || (scope.nested && file.parent.as_ref() == Some(id))
                })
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
    let caller = scope
        .active_file
        .as_ref()
        .and_then(|path| path.canonicalize().ok());
    let caller_id = caller
        .as_ref()
        .and_then(|caller| {
            chosen
                .iter()
                .find(|file| file.path.canonicalize().ok().as_ref() == Some(caller))
        })
        .map(|file| file.session_id.clone());
    let caller_parent = caller
        .as_ref()
        .and_then(|caller| {
            chosen.iter().find(|file| {
                file.parent.is_none()
                    && file
                        .path
                        .with_extension("")
                        .canonicalize()
                        .ok()
                        .is_some_and(|directory| caller.starts_with(directory))
            })
        })
        .map(|file| file.session_id.clone());
    let before = chosen.len();
    let files: Vec<SessionFile> = chosen
        .into_iter()
        .filter(|file| {
            Some(&file.session_id) != caller_id.as_ref()
                && Some(&file.session_id) != caller_parent.as_ref()
                && !file
                    .parent
                    .as_ref()
                    .is_some_and(|parent| Some(parent) == caller_id.as_ref())
                && !scope.active.contains(&file.session_id)
                && !file
                    .parent
                    .as_ref()
                    .is_some_and(|parent| scope.active.contains(parent))
        })
        .collect();
    Ok(Selection {
        active_excluded: files.len() < before,
        files,
    })
}

impl Scope {
    pub fn needs_nested(&self) -> bool {
        self.nested || matches!(&self.target, Target::Session(id) if id.contains('/'))
    }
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
