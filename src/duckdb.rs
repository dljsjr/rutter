use std::ffi::OsStr;
use std::process::Command;

use serde::de::DeserializeOwned;

pub fn query_with<T: DeserializeOwned>(
    program: impl AsRef<OsStr>,
    select: &str,
) -> anyhow::Result<Vec<T>> {
    let sql = format!("SET preserve_insertion_order = false; {select};");
    let output = Command::new(program)
        .args(["-no-agent", "-no-init", "-jsonlines", "-c", &sql])
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                anyhow::anyhow!("duckdb command not found on PATH: {error}")
            } else {
                error.into()
            }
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
