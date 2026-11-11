use std::ffi::OsStr;
use std::io::Write;
use std::process::{Command, Stdio};

use serde::de::DeserializeOwned;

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
