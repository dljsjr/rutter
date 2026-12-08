use serde::Serialize;

use crate::context::ContextWindow;
use crate::{block::Kind, error::Error, format, scope::Source, session, show_output};

#[derive(Serialize)]
struct BatchReport {
    windows: Vec<ContextWindow>,
}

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

pub fn show_batch(
    source: &Source,
    anchors: &[session::ContextAnchor<'_>],
    before: usize,
    after: usize,
    kinds: &[Kind],
    format: format::Format,
) -> Result<String, Error> {
    let report = BatchReport {
        windows: session::context_batch(source, anchors, before, after, kinds)?,
    };
    format::render(format, 1, &report, |report| {
        show_output::render_batch(&report.windows)
    })
}
