use super::{candidate, single, Resolver, Sourced};
use crate::statements::SqlBoundPin;
use sqlparser::ast::Expr;

pub(super) fn equate(
    left: &Expr,
    right: &Expr,
    null_safe: bool,
    resolver: &Resolver,
    restricted: &[usize],
    out: &mut Vec<(usize, SqlBoundPin)>,
) {
    let start = out.len();
    for (target, value) in [(left, right), (right, left)] {
        pin(target, null_safe, resolver, restricted, out, |item| {
            resolver.source(value, item)
        });
    }
    single::mark(&mut out[start..]);
}

/// `target IN (…)` and `target = ANY(…)`, where the catalog decides later what `target` is:
/// the owner of a bare column, an index on the same expression, or a column a `CHECK` folds.
pub(super) fn pin_any(
    target: &Expr,
    resolver: &Resolver,
    restricted: &[usize],
    out: &mut Vec<(usize, SqlBoundPin)>,
    mut source_for: impl FnMut(usize) -> Option<Sourced>,
) {
    candidate::pin(target, false, resolver, restricted, out, &mut source_for);
    pin(target, false, resolver, restricted, out, source_for);
}

fn pin(
    target: &Expr,
    null_safe: bool,
    resolver: &Resolver,
    restricted: &[usize],
    out: &mut Vec<(usize, SqlBoundPin)>,
    mut source_for: impl FnMut(usize) -> Option<Sourced>,
) {
    if resolver.column(target).is_some() {
        return;
    }
    for &item in restricted {
        if !resolver.is_table(item) {
            continue;
        }
        let Some(expression) = resolver.canonical_for_item(target, item) else {
            continue;
        };
        let Some(sourced) = source_for(item) else {
            continue;
        };
        out.push((
            item,
            SqlBoundPin {
                alternative: None,
                column: String::new(),
                unqualified_candidate: false,
                expression: Some(expression),
                source: sourced.source,
                null_safe,
                reads: sourced.reads,
                qualified_reads: sourced.qualified_reads,
                peer_column: None,
                single_value: false,
            },
        ));
    }
}
