//! Unknown occurrences for labels the walker could not accept.
use super::{done, Ctx};
use crate::source::types::PostgresSqlProceduralOccurrence;

/// Merge ordered mismatches into their enclosing occurrence without rescanning siblings.
pub(super) fn insert(
    occurrences: &mut Vec<PostgresSqlProceduralOccurrence>,
    mismatches: &mut std::iter::Peekable<impl Iterator<Item = PostgresSqlProceduralOccurrence>>,
    end: usize,
) {
    let mut merged = Vec::with_capacity(occurrences.len());
    for mut occurrence in std::mem::take(occurrences) {
        // A closing label follows its block's children. Earlier sibling labels
        // were consumed by their owning occurrence, so no prefix insertion is needed.
        if mismatches
            .peek()
            .is_some_and(|mismatch| mismatch.span.start.offset < occurrence.span.end.offset)
        {
            insert(
                &mut occurrence.occurrences,
                mismatches,
                occurrence.span.end.offset,
            );
        }
        merged.push(occurrence);
    }
    while mismatches
        .peek()
        .is_some_and(|mismatch| mismatch.span.start.offset < end)
    {
        merged.push(mismatches.next().unwrap());
    }
    *occurrences = merged;
}
pub(super) fn unrecognized(ctx: &Ctx<'_>) -> PostgresSqlProceduralOccurrence {
    let start = ctx
        .index
        .saturating_sub(1)
        .min(ctx.tokens.len().saturating_sub(1));
    done(
        ctx,
        crate::source::types::PostgresSqlProceduralOccurrenceKind::Unknown,
        start,
        Vec::new(),
    )
}
