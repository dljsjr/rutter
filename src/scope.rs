use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFile {
    pub path: PathBuf,
    pub session_id: String,
    pub project_dir: String,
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

pub fn discover(root: &Path) -> anyhow::Result<Vec<SessionFile>> {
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
        for path in read_dir_or_empty(&directory)? {
            if path
                .extension()
                .is_none_or(|extension| extension != "jsonl")
                || !path.is_file()
            {
                continue;
            }
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let session_id = stem
                .split_once('_')
                .map_or(stem.as_ref(), |(_, id)| id)
                .to_owned();
            files.push(SessionFile {
                path,
                session_id,
                project_dir: project_dir.clone(),
            });
        }
    }
    if files.is_empty() {
        anyhow::bail!("no session files under {}", root.display());
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: PathBuf,
    pub dir_name: String,
}

impl Project {
    pub fn resolve(path: &Path, cwd: &Path) -> Project {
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
        let dir_name = format!("--{}--", relative.replace(['/', '\\', ':'], "-"));
        Project {
            path: PathBuf::from(format!("/{relative}")),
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
            .filter(|file| file.project_dir == project.dir_name)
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
