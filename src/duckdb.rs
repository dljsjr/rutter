use std::collections::HashMap;
use std::ffi::OsStr;
use std::fmt;
use std::io::Write;
use std::process::{Command, Stdio};

use serde::de::DeserializeOwned;

use crate::scope::SessionFile;

struct PreparedFile<'a> {
    path: &'a str,
    literal: String,
}

pub struct FilePlan<'a> {
    files: Vec<PreparedFile<'a>>,
    session_ids: HashMap<&'a str, &'a str>,
}

impl<'a> FilePlan<'a> {
    pub fn new(files: &'a [SessionFile]) -> anyhow::Result<Self> {
        Self::prepare(files, "session file")
    }

    pub(crate) fn single(file: &'a SessionFile) -> anyhow::Result<Self> {
        Self::prepare(std::slice::from_ref(file), "session path")
    }

    fn prepare(files: &'a [SessionFile], path_label: &str) -> anyhow::Result<Self> {
        let mut plan = Self {
            files: Vec::with_capacity(files.len()),
            session_ids: HashMap::with_capacity(files.len()),
        };
        for file in files {
            let path = file.path.to_str().ok_or_else(|| {
                anyhow::anyhow!("{path_label} is not valid UTF-8: {}", file.path.display())
            })?;
            plan.files.push(PreparedFile {
                path,
                literal: format!("'{}'", path.replace('\'', "''")),
            });
            plan.session_ids.insert(path, &file.session_id);
        }
        Ok(plan)
    }

    pub fn sql(&self) -> String {
        file_list(self.files.iter())
    }

    pub fn session_id(&self, filename: &str) -> anyhow::Result<String> {
        self.session_ids
            .get(filename)
            .map(|id| (*id).to_owned())
            .ok_or_else(|| anyhow::anyhow!("duckdb returned unknown file {filename}"))
    }
}

fn file_list<'a>(files: impl Iterator<Item = &'a PreparedFile<'a>>) -> String {
    let literals: Vec<_> = files.map(|file| file.literal.as_str()).collect();
    format!("[{}]", literals.join(", "))
}

#[derive(Debug)]
struct QueryFailure {
    stderr: String,
    missing_file: Option<usize>,
}

impl fmt::Display for QueryFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "duckdb failed: {}", self.stderr)
    }
}

impl std::error::Error for QueryFailure {}

fn missing_listed_file(stderr: &str, attempted: &[&PreparedFile<'_>]) -> Option<usize> {
    let (path_and_tail, suffix) = if let Some(path) =
        stderr.strip_prefix("IO Error: No files found that match the pattern \"")
    {
        (path, "\"\n")
    } else {
        (
            stderr.strip_prefix("IO Error: Cannot open file \"")?,
            "\": No such file or directory\n",
        )
    };
    attempted.iter().position(|file| {
        path_and_tail
            .strip_prefix(file.path)
            .is_some_and(|tail| tail.starts_with(suffix))
    })
}

fn query_attempt<T: DeserializeOwned>(
    program: impl AsRef<OsStr>,
    select: &str,
    attempted: &[&PreparedFile<'_>],
) -> anyhow::Result<Vec<T>> {
    let sql = format!("SET preserve_insertion_order = false; {select};");
    let mut child = Command::new(program)
        .args(["-no-agent", "-no-init", "-jsonlines"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                anyhow::anyhow!("duckdb command not found on PATH: {error}")
            } else {
                error.into()
            }
        })?;
    let stdin = child.stdin.take();
    let output = std::thread::scope(|scope| {
        scope.spawn(move || {
            if let Some(mut stdin) = stdin {
                let _ = stdin.write_all(sql.as_bytes());
            }
        });
        child.wait_with_output()
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let missing_file = missing_listed_file(&stderr, attempted);
        return Err(QueryFailure {
            stderr: stderr.into_owned(),
            missing_file,
        }
        .into());
    }
    output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).map_err(Into::into))
        .collect()
}

pub fn query_with<T: DeserializeOwned>(
    program: impl AsRef<OsStr>,
    select: &str,
) -> anyhow::Result<Vec<T>> {
    query_attempt(program, select, &[])
}

pub fn query<T: DeserializeOwned>(select: &str) -> anyhow::Result<Vec<T>> {
    query_with("duckdb", select)
}

pub fn query_files_with<T: DeserializeOwned>(
    program: impl AsRef<OsStr>,
    plan: &FilePlan<'_>,
    select: impl Fn(&str) -> String,
) -> anyhow::Result<Vec<T>> {
    let mut attempted: Vec<_> = plan.files.iter().collect();
    let mut retries = 0;
    loop {
        if attempted.is_empty() {
            return Ok(Vec::new());
        }
        let error = match query_attempt(
            &program,
            &select(&file_list(attempted.iter().copied())),
            &attempted,
        ) {
            Ok(rows) => return Ok(rows),
            Err(error) => error,
        };
        if retries == 3 {
            return Err(error);
        }
        let Some(index) = error
            .downcast_ref::<QueryFailure>()
            .and_then(|failure| failure.missing_file)
        else {
            return Err(error);
        };
        attempted.remove(index);
        retries += 1;
    }
}

pub fn query_files<T: DeserializeOwned>(
    plan: &FilePlan<'_>,
    select: impl Fn(&str) -> String,
) -> anyhow::Result<Vec<T>> {
    query_files_with("duckdb", plan, select)
}
