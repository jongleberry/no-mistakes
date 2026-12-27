//! The SQL text one outcome of a helper contributes at its call.

use crate::codebase::postgres::{Outcome, RecoveredSql, Ret, SiteKind};

/// An ordinary-template interpolation is text only after every helper path
/// returns one source-mapped, marker-free string.
pub(super) fn clause_text(outcome: Outcome, kind: SiteKind) -> Option<RecoveredSql> {
    let Ret::Str(value, Some(text)) = outcome.ret else {
        return None;
    };
    // Plain interpolation copies the whole string, including line breaks that
    // terminate SQL comments. Keep the single-line limit for member holes.
    if kind != SiteKind::PlainClause && value.contains(['\n', '\r']) {
        return None;
    }
    if text.sql != value || value.contains(['\0', '\u{10FFFE}', '\u{10FFFF}']) {
        return None;
    }
    Some(text)
}

/// What fills the hole: the suffix appended to the caller's builder, or the
/// value the helper returned.
pub(super) fn hole_text(
    outcome: Outcome,
    builder: Option<usize>,
    value_used: bool,
) -> Option<RecoveredSql> {
    match builder {
        Some(index) => {
            // A value-position call yields the helper's result, which must be
            // the very builder it was given for `base + suffix` to hold.
            if value_used && outcome.ret != Ret::Param(index) {
                return None;
            }
            outcome
                .suffixes
                .into_iter()
                .find(|(param, _)| *param == index)
                .and_then(|(_, text)| text)
        }
        None => match outcome.ret {
            Ret::Sql(text) => Some(text),
            Ret::Str(_, Some(text)) => Some(text),
            _ => None,
        },
    }
}
