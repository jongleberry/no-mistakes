//! What is still known about an executor query that was not read.
use no_mistakes_postgres_engine::embedded::{CallSqlFragment, CallSqlFragmentAssembly, QueryStart};
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts};

/// Whether a text that the query at `span` can be passes `test`, which also has to
/// hold when nothing is known. `test` gets the text and whether more may follow.
pub(crate) fn text_may(
    call: &EmbeddedSqlCall,
    prefix: Option<&str>,
    embedded: &EmbeddedSqlFileFacts,
    span: (u32, u32),
    mut test: impl FnMut(&str, bool) -> bool,
) -> bool {
    if let Some(query) = embedded.object_queries.get(&span) {
        let mut arms = query.arms.iter().map(|arm| Known {
            call: &arm.call,
            prefix: None,
            starts: &arm.starts,
            pieces: &arm.fragments,
            grows: query.may_grow(),
            span,
        });
        if arms.any(|arm| arm.may(&mut test)) {
            return true;
        }
        if query.object {
            return false;
        }
    }
    let known = Known {
        call,
        prefix,
        starts: embedded.query_starts.get(&span).map_or(&[], Vec::as_slice),
        pieces: embedded
            .call_fragments
            .get(&span)
            .map_or(&[], Vec::as_slice),
        grows: false,
        span,
    };
    known.may(&mut test)
}

/// What is known of one query, or of one arm of a choice.
struct Known<'a> {
    call: &'a EmbeddedSqlCall,
    prefix: Option<&'a str>,
    starts: &'a [QueryStart],
    pieces: &'a [CallSqlFragment],
    /// Other code may add to the text.
    grows: bool,
    span: (u32, u32),
}

impl Known<'_> {
    fn may(&self, test: &mut impl FnMut(&str, bool) -> bool) -> bool {
        if !self.starts.is_empty() {
            let mut starts = self.starts.iter();
            return starts.any(|start| test(&start.sql, self.grows || start.open));
        }
        let open = self.grows || !self.pieces.iter().all(|piece| self.holds(piece));
        let cut = self.call.sql_text.as_deref();
        if !self.call.variants.is_empty() {
            // The pieces are only of the texts that no variant has.
            let mut variants = self.call.variants.iter();
            return variants.any(|variant| test(&variant.sql_text, open || cut.is_some()))
                || templates(self.pieces).any(|piece| test(&piece.sql, true));
        }
        let mut whole = templates(self.pieces).peekable();
        if let Some(cut) = cut.or(self.prefix) {
            // The text ends at a helper that was not found. A template goes on.
            let goes_on = |piece: &CallSqlFragment| piece.sql.starts_with(cut.trim_end());
            if !whole.clone().any(goes_on) && test(cut, true) {
                return true;
            }
        } else if whole.peek().is_none() {
            return true;
        }
        whole.any(|piece| test(&piece.sql, open))
    }

    /// Whether `piece` is written in the call and is not appended to it. A variable
    /// or a helper's result may have been appended to since.
    fn holds(&self, piece: &CallSqlFragment) -> bool {
        piece.append_site.is_none()
            && !piece.deferred_append
            && piece.span.0 >= self.span.0
            && piece.span.1 <= self.span.1
    }
}

/// The templates that may be the whole query, each with a marker for every value.
/// An appended piece, or the text after an unread one, is not where a statement
/// starts.
fn templates(fragments: &[CallSqlFragment]) -> impl Iterator<Item = &CallSqlFragment> + Clone {
    fragments.iter().filter(|fragment| {
        fragment.append_site.is_none()
            && !fragment.deferred_append
            && fragment.assembly != CallSqlFragmentAssembly::TrailingPiece
    })
}
