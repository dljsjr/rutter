use crate::{block::Kind, error::Error, format, scope::Source, session, show_output};

pub fn show(
    source: &Source,
    session_id: &str,
    anchor_id: &str,
    before: usize,
    after: usize,
    kinds: &[Kind],
    format: format::Format,
) -> Result<String, Error> {
    let window = session::context(source, session_id, anchor_id, before, after, kinds)?;
    format::render(format, 1, &window, show_output::render)
}
