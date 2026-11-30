use std::ops::ControlFlow;

use sqlparser::ast::{Expr, TableFactor, Visit, Visitor};

use super::{classify_call, isolation_setting, SqlIsolation};

pub(super) fn possible_default_isolation(node: &impl Visit) -> Option<SqlIsolation> {
    node.visit(&mut PossibleDefaultIsolation).break_value()
}

struct PossibleDefaultIsolation;

impl Visitor for PossibleDefaultIsolation {
    type Break = SqlIsolation;

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<Self::Break> {
        match expr {
            Expr::Function(function) if isolation_setting(function).is_some() => {
                ControlFlow::Break(SqlIsolation::Unknown)
            }
            _ => ControlFlow::Continue(()),
        }
    }

    fn pre_visit_table_factor(&mut self, table: &TableFactor) -> ControlFlow<Self::Break> {
        let (name, args) = match table {
            TableFactor::Table {
                name,
                args: Some(args),
                ..
            } => (name, &args.args),
            TableFactor::Function { name, args, .. } => (name, args),
            _ => return ControlFlow::Continue(()),
        };
        if classify_call(name, args).is_some() {
            ControlFlow::Break(SqlIsolation::Unknown)
        } else {
            ControlFlow::Continue(())
        }
    }
}
