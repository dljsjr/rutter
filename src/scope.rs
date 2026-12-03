use crate::error::Error;
use crate::harness::{Harness, Listing};
use regex::{Regex, RegexBuilder};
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

pub(crate) fn read_or_missing<T>(result: io::Result<T>, path: &Path) -> Result<Option<T>, Error> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(Error::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn read_dir_or_empty(path: &Path) -> Result<Vec<fs::DirEntry>, Error> {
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
) -> Result<Vec<SessionFile>, Error> {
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

fn nested_files(harness: Harness, parent: &SessionFile) -> Result<Vec<SessionFile>, Error> {
    let mut files = Vec::new();
    let mut directories = vec![(parent.path.with_extension(""), PathBuf::new())];
    while let Some((current, current_relative)) = directories.pop() {
        for entry in read_dir_or_empty(&current)? {
            let path = entry.path();
            let relative = current_relative.join(entry.file_name());
            let Some(file_type) = read_or_missing(entry.file_type(), &path)? else {
                continue;
            };
            if file_type.is_dir() {
                directories.push((path, relative));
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
            let relative = relative
                .with_extension("")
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

fn folder_files(source: &Source) -> Result<Vec<SessionFile>, Error> {
    match &source.location {
        Location::SessionDir(directory) => session_files(source.harness, directory, None),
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
            Ok(files)
        }
    }
}

pub fn list(source: &Source) -> Result<Vec<SessionFile>, Error> {
    let mut files = match source.harness.listing(&source.location)? {
        Listing::Files(files) => files
            .into_iter()
            .filter(|file| file.parent.is_none())
            .collect(),
        Listing::ProjectFolders => folder_files(source)?,
    };
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub fn list_nested(source: &Source) -> Result<Vec<SessionFile>, Error> {
    let mut files = match source.harness.listing(&source.location)? {
        Listing::Files(files) => files,
        Listing::ProjectFolders => {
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
            files
        }
    };
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub fn discover(source: &Source) -> Result<Vec<SessionFile>, Error> {
    require_files(source, list(source)?)
}

pub fn discover_nested(source: &Source) -> Result<Vec<SessionFile>, Error> {
    require_files(source, list_nested(source)?)
}

fn require_files(source: &Source, files: Vec<SessionFile>) -> Result<Vec<SessionFile>, Error> {
    if files.is_empty() {
        return Err(Error::NoSessionFiles {
            path: source.path().to_path_buf(),
        });
    }
    Ok(files)
}

pub(crate) fn glob_regex(pattern: &str, case_insensitive: bool) -> Result<Regex, regex::Error> {
    let glob = regex::escape(pattern)
        .replace(r"\*", ".*")
        .replace(r"\?", ".");
    RegexBuilder::new(&format!(r"\A{glob}\z"))
        .case_insensitive(case_insensitive)
        .dot_matches_new_line(true)
        .build()
}

#[derive(Debug, Clone)]
enum ProjectDir {
    Name(String),
    Pattern(Regex),
}

#[derive(Debug, Clone)]
pub struct Project {
    path: PathBuf,
    dir: ProjectDir,
}

impl Project {
    pub fn resolve(
        harness: Harness,
        path: &Path,
        cwd: &Path,
        home: Option<&Path>,
    ) -> Result<Self, regex::Error> {
        let is_pattern = path.to_string_lossy().contains(['*', '?']);
        let joined = if let Some(home) = home
            && let Ok(relative) = path.strip_prefix("~")
        {
            cwd.join(home.join(relative))
        } else {
            cwd.join(path)
        };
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
        let absolute = format!("/{}", parts.join("/"));
        let dir = if is_pattern {
            ProjectDir::Pattern(glob_regex(&harness.project_dir_pattern(&absolute), false)?)
        } else {
            ProjectDir::Name(harness.project_dir(&absolute))
        };
        Ok(Self {
            path: PathBuf::from(absolute),
            dir,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn matches(&self, dir_name: &str) -> bool {
        match &self.dir {
            ProjectDir::Name(name) => dir_name == name,
            ProjectDir::Pattern(pattern) => pattern.is_match(dir_name),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Target {
    All,
    Project(Project),
    Session(String),
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub target: Target,
    pub exclude_projects: Vec<Project>,
    pub active: Vec<String>,
    pub active_file: Option<PathBuf>,
    pub nested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub files: Vec<SessionFile>,
    pub active_excluded: bool,
}

pub fn select(
    harness: Harness,
    files: Vec<SessionFile>,
    scope: &Scope,
) -> Result<Selection, Error> {
    let project = match &scope.target {
        Target::All => None,
        Target::Project(project) => Some(project),
        Target::Session(id) => {
            let chosen: Vec<SessionFile> = files
                .into_iter()
                .filter(|file| {
                    &file.session_id == id || (scope.nested && file.parent.as_ref() == Some(id))
                })
                .collect();
            if chosen.is_empty() {
                return Err(Error::SessionNotFound {
                    session_id: id.clone(),
                });
            }
            return Ok(Selection {
                files: chosen,
                active_excluded: false,
            });
        }
    };
    let chosen: Vec<_> = files
        .into_iter()
        .filter(|file| scope.nested || file.parent.is_none())
        .filter(|file| {
            let dir = file.project_dir.as_deref();
            project.is_none_or(|project| dir.is_some_and(|dir| project.matches(dir)))
                && !dir.is_some_and(|dir| {
                    scope
                        .exclude_projects
                        .iter()
                        .any(|project| project.matches(dir))
                })
        })
        .collect();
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
                && !scope
                    .active
                    .iter()
                    .any(|active| harness.covers(active, file))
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
