use crate::{format, scope::Source, session, show_output};

pub fn show(
    source: &Source,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
    format: format::Format,
) -> anyhow::Result<String> {
    let window = session::context(source, session_id, anchor_id, before, after)?;
    format::render(format, &window, show_output::render)
}
