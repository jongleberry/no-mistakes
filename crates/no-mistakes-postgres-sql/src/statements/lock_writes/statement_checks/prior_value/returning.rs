use super::qualified_column;
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Expr, Query, Update, Visit, Visitor};
use std::ops::ControlFlow;

pub(super) fn prior_reads(update: &Update, alias: &str, prior: &[String]) -> Option<Vec<String>> {
    if update
        .assignments
        .visit(&mut Referenced {
            alias,
            columns: prior,
            assignments: true,
            query_depth: 0,
            unqualified: Vec::new(),
        })
        .is_break()
    {
        return None;
    }
    let mut returning = Referenced {
        alias,
        columns: prior,
        assignments: false,
        query_depth: 0,
        unqualified: Vec::new(),
    };
    let qualified = update.returning.as_ref()?.visit(&mut returning).is_break();
    if !qualified && returning.unqualified.is_empty() {
        return None;
    }
    Some(if qualified {
        Vec::new()
    } else {
        returning.unqualified
    })
}

struct Referenced<'a> {
    alias: &'a str,
    columns: &'a [String],
    assignments: bool,
    unqualified: Vec<String>,
    query_depth: usize,
}

impl Visitor for Referenced<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if !self.assignments && self.query_depth != 0 {
            return ControlFlow::Continue(());
        }
        let column = match unwrap_expr(expr) {
            Expr::Identifier(column) => {
                let name = ident_key(column);
                if self.assignments && name == self.alias {
                    return ControlFlow::Break(());
                }
                if !self.assignments {
                    if name == self.alias
                        || self
                            .columns
                            .iter()
                            .filter(|&column| column == &name)
                            .count()
                            == 1
                    {
                        self.unqualified.push(name);
                    }
                    return ControlFlow::Continue(());
                }
                Some(name)
            }
            _ => qualified_column(expr, self.alias),
        };
        if column.is_some_and(|column| self.columns.contains(&column)) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}
