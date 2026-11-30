use super::{cte_delete, helpers, simple_select_table, StatementLockCheck};
use crate::idents::ident_key;
use sqlparser::ast::{Expr, Query, SetExpr, TableFactor, Visit, Visitor};
use std::ops::ControlFlow;

pub(super) fn redundancy(query: &Query, relation: &str, column: String) -> StatementLockCheck {
    StatementLockCheck::RedundantSubquery {
        relation: relation.to_owned(),
        non_null_column: (!explicit_non_null(query, &column)).then_some(column),
    }
}

pub(super) fn explicit_non_null(query: &Query, column: &str) -> bool {
    simple_select_table(query)
        .and_then(|table| helpers::qualifier(&table.relation))
        .is_some_and(|qualifier| {
            matches!(query.body.as_ref(), SetExpr::Select(select)
                if select.selection.as_ref().is_some_and(|selection|
                    cte_delete::non_null(selection, &qualifier, column)))
        })
}

pub(super) fn uncorrelated(query: &Query, table: &TableFactor) -> bool {
    helpers::qualifier(table)
        .is_some_and(|name| query.visit(&mut Local { query, name: &name }).is_continue())
}

struct Local<'a> {
    query: &'a Query,
    name: &'a str,
}

impl Visitor for Local<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        if std::ptr::eq(query, self.query) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if let Expr::CompoundIdentifier(parts) = expr {
            if !matches!(parts.as_slice(), [table, _] if ident_key(table) == self.name) {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }
}
