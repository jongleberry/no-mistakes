//! Locking queries nested in an `UPDATE`, `DELETE` or `INSERT`.

use super::collect::{metadata_for_query, LockOutput};
use super::has_for_update;
use crate::erased_visit::VisitErased;
use sqlparser::ast::{Expr, Query, Statement, Visitor};
use std::ops::ControlFlow;

/// Records the locking queries of a write, wherever the write holds them: `WHERE`, `FROM`,
/// `USING`, `SET`, `RETURNING` or the source of an `INSERT`. A locking query inside `EXISTS`
/// is not recorded; it marks the output unresolved instead.
pub(super) fn collect_from_write(
    statement: &Statement,
    out: &mut impl LockOutput,
    positions: &[(u32, u32)],
) {
    let _ = statement.visit_erased(&mut WriteLocks {
        out,
        positions,
        exists_depth: 0,
    });
}

struct WriteLocks<'a, O> {
    out: &'a mut O,
    positions: &'a [(u32, u32)],
    exists_depth: usize,
}

impl<O: LockOutput> Visitor for WriteLocks<'_, O> {
    type Break = ();

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.exists_depth += usize::from(matches!(expr, Expr::Exists { .. }));
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.exists_depth -= usize::from(matches!(expr, Expr::Exists { .. }));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        // `EXISTS` stops at the first row, so how many rows it locks is not known.
        if self.exists_depth > 0 {
            if has_for_update(&query.locks) {
                self.out.unresolved();
            }
        } else if let Some(mut metadata) = metadata_for_query(query, self.positions) {
            metadata.in_write = true;
            self.out.record(query, metadata);
        }
        ControlFlow::Continue(())
    }
}
