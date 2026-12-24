//! What is still known about an executor query that was not read.
use no_mistakes_postgres_engine::embedded::CallSqlFragment;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts};

/// Whether the text that may start the query at `span` passes `test`, which
/// also has to hold when nothing is known.
pub(crate) fn start_may(
    call: &EmbeddedSqlCall,
    prefix: Option<&str>,
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
    test: impl Fn(&str) -> bool,
) -> bool {
    let written = embedded.object_starts.get(&span);
    if written.is_some_and(|start| start.arms.iter().any(|arm| test(arm))) {
        return true;
    }
    if !call.variants.is_empty() {
        return call.variants.iter().any(|variant| test(&variant.sql_text));
    }
    let object = written.and_then(|start| start.object.as_deref());
    if let Some(text) = call.sql_text.as_deref().or(prefix).or(object) {
        return test(text);
    }
    let mut known = templates(embedded, span).peekable();
    known.peek().is_none() || known.any(|fragment| test(&fragment.sql))
}

/// The templates that may be the whole query of the call at `span`, each with a
/// marker for every value. An appended piece is not where a statement starts.
pub(crate) fn templates(
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
) -> impl Iterator<Item = &CallSqlFragment> {
    embedded
        .call_fragments
        .get(&span)
        .into_iter()
        .flatten()
        .filter(|fragment| fragment.append_site.is_none() && !fragment.deferred_append)
}
