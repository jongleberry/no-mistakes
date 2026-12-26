//! Standalone fragment mediation: what a returned value's holes mean.

use super::super::sentinel;
use crate::embedded::EmbeddedSqlFragment;

/// A returned value may be markup or other text rather than SQL. When its
/// readable text cannot start a statement it is markup, and the text stays so
/// the rules judge the final form. When readable text precedes the first hole
/// the published placeholder form stays, which the shape rules read like any
/// builder fragment. Otherwise nothing readable precedes the first hole, so
/// the rule cannot tell whether the value was SQL: the text is not statically
/// recoverable.
pub(super) fn mediate_returned(fragment: &mut EmbeddedSqlFragment) {
    if !fragment.returned {
        return;
    }
    if !fragment.sql_text.as_deref().is_some_and(sentinel::contains) {
        return;
    }
    let text = fragment.sql_text.take().unwrap_or_default();
    if !no_mistakes_postgres_sql::statement_start::can_start_statement(&text)
        || readable_before_hole(&text)
    {
        fragment.sql_text = Some(text);
        return;
    }
    fragment.recovered_placeholder_positions.clear();
}

/// Whether anything but whitespace and comments precedes the first hole. An
/// unterminated comment opener still reads as comment text, never as content.
fn readable_before_hole(text: &str) -> bool {
    let mut rest = sentinel::prefix(text).trim_start();
    loop {
        if let Some(comment) = rest.strip_prefix("--") {
            match comment.split_once('\n') {
                Some((_, tail)) => rest = tail.trim_start(),
                None => return false,
            }
            continue;
        }
        if let Some(comment) = rest.strip_prefix("/*") {
            match comment.split_once("*/") {
                Some((_, tail)) => rest = tail.trim_start(),
                None => return false,
            }
            continue;
        }
        return !rest.is_empty();
    }
}
