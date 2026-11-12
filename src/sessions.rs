use crate::scope::{Scope, Source};
use crate::time::TimeRange;

pub fn sessions(
    source: &Source,
    scope: &Scope,
    range: &TimeRange,
    limit: usize,
) -> anyhow::Result<String> {
    let selection = crate::scope::select(crate::scope::discover(source)?, scope)?;
    let mut rows = crate::summary::summaries(source.harness, &selection.files, range)?;
    let total = rows.len();
    rows.truncate(limit);
    let mut rendered = crate::sessions_output::render(&rows, total);
    rendered.push_str(&crate::output::selection_scope_line(
        source.harness,
        &selection,
        scope,
        range,
    ));
    Ok(rendered)
}
