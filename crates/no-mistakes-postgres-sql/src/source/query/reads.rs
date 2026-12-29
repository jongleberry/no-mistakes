//! Prepared key proofs need every nested read, even when the surrounding
//! expression cannot establish a mandatory equality.
use super::{Collector, CteEnvironment, PostgresSqlQueryClause as Clause};
use crate::erased_visit::VisitErased;
use sqlparser::ast::{Expr, Query, Visit, Visitor};
use std::ops::ControlFlow;

pub(super) fn opaque(expr: &Expr) -> bool {
    !matches!(
        expr,
        Expr::Nested(_)
            | Expr::BinaryOp { .. }
            | Expr::UnaryOp { .. }
            | Expr::Exists { .. }
            | Expr::Subquery(_)
            | Expr::In { .. }
    )
}

impl Collector<'_, '_> {
    pub(super) fn nested_reads(
        &mut self,
        node: &impl Visit,
        scope: usize,
        clause: Clause,
        env: &CteEnvironment,
    ) {
        let mut visitor = NestedReads {
            depth: 0,
            collect: |query: &Query| {
                let owner = self.facts.scopes[scope].cte_definition_id;
                self.query(query, Some(scope), Some(scope), clause, env, owner);
            },
        };
        let _ = node.visit_erased(&mut visitor);
    }
}

struct NestedReads<F> {
    depth: usize,
    collect: F,
}

impl<F: FnMut(&Query)> Visitor for NestedReads<F> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        // The query collector owns deeper scopes and their CTE environments.
        if self.depth == 0 {
            (self.collect)(query);
        }
        self.depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.depth -= 1;
        ControlFlow::Continue(())
    }
}
