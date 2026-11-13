use std::ffi::OsStr;
use std::io::Write;
use std::process::{Command, Stdio};

use serde::de::DeserializeOwned;

use crate::scope::{FileList, SessionFile};

pub fn query_with<T: DeserializeOwned>(
    program: impl AsRef<OsStr>,
    select: &str,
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
        anyhow::bail!("duckdb failed: {}", String::from_utf8_lossy(&output.stderr));
    }
    output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).map_err(Into::into))
        .collect()
}

pub fn query<T: DeserializeOwned>(select: &str) -> anyhow::Result<Vec<T>> {
    query_with("duckdb", select)
}

pub fn query_files_with<T: DeserializeOwned>(
    program: impl AsRef<OsStr>,
    files: &[SessionFile],
    select: impl Fn(&str) -> String,
) -> anyhow::Result<Vec<T>> {
    let mut remaining = files.to_vec();
    let mut retries = 0;
    loop {
        if remaining.is_empty() {
            return Ok(Vec::new());
        }
        let list = FileList::new(&remaining)?;
        let error = match query_with(&program, &select(list.sql())) {
            Ok(rows) => return Ok(rows),
            Err(error) => error,
        };
        if retries == 3 {
            return Err(error);
        }
        let message = error.to_string();
        let Some(index) = remaining.iter().position(|file| {
            [
                format!(
                    "duckdb failed: IO Error: No files found that match the pattern \"{}\"\n",
                    file.path.display()
                ),
                format!(
                    "duckdb failed: IO Error: Cannot open file \"{}\": No such file or directory\n",
                    file.path.display()
                ),
            ]
            .iter()
            .any(|prefix| message.starts_with(prefix))
        }) else {
            return Err(error);
        };
        remaining.remove(index);
        retries += 1;
    }
}

pub fn query_files<T: DeserializeOwned>(
    files: &[SessionFile],
    select: impl Fn(&str) -> String,
) -> anyhow::Result<Vec<T>> {
    query_files_with("duckdb", files, select)
}
