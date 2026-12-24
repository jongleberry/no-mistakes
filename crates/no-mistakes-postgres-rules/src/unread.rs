//! What is still known about an executor query that was not read.
use no_mistakes_postgres_engine::embedded::{CallSqlFragment, CallSqlFragmentAssembly, QueryArm};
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
    if let Some(query) = embedded.object_queries.get(&span) {
        let arm_may = |arm: &QueryArm| known_may(&arm.call, None, templates(&arm.fragments), &test);
        if query.object || query.arms.iter().any(arm_may) {
            return query.arms.iter().any(arm_may);
        }
    }
    if let Some(starts) = embedded.query_starts.get(&span) {
        return starts.iter().any(|start| test(start));
    }
    let fragments = embedded.call_fragments.get(&span).into_iter().flatten();
    known_may(call, prefix, templates(fragments), &test)
}

fn known_may<'a>(
    call: &EmbeddedSqlCall,
    prefix: Option<&str>,
    templates: impl Iterator<Item = &'a CallSqlFragment>,
    test: &impl Fn(&str) -> bool,
) -> bool {
    if !call.variants.is_empty() {
        return call.variants.iter().any(|variant| test(&variant.sql_text));
    }
    if let Some(text) = call.sql_text.as_deref().or(prefix) {
        return test(text);
    }
    let mut known = templates.peekable();
    known.peek().is_none() || known.any(|fragment| test(&fragment.sql))
}

/// The templates that may be the whole query, each with a marker for every value.
/// An appended piece, or the text after an unread one, is not where a statement
/// starts.
pub(crate) fn templates<'a>(
    fragments: impl IntoIterator<Item = &'a CallSqlFragment>,
) -> impl Iterator<Item = &'a CallSqlFragment> {
    fragments.into_iter().filter(|fragment| {
        fragment.append_site.is_none()
            && !fragment.deferred_append
            && fragment.assembly != CallSqlFragmentAssembly::TrailingPiece
    })
}
