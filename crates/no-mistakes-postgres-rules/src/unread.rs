//! What is still known about an executor query that was not read.
use no_mistakes_postgres_engine::embedded::CallSqlFragment;
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;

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
