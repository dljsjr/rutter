use std::path::Path;

use crate::{session, show_output};

pub fn show(
    root: &Path,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
) -> anyhow::Result<String> {
    let window = session::context(root, session_id, anchor_id, before, after)?;
    Ok(show_output::render(&window))
}
