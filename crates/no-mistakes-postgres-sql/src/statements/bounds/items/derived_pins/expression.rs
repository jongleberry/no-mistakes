//! A pin on an expression over one output column, such as `lower(q.name)`.
use crate::erased_visit_fn::visit_expressions_mut;
use crate::idents::ident_key;
use crate::statements::SqlBoundPin;
use sqlparser::ast::{Expr, Ident};
use std::ops::ControlFlow;

/// The output column that the pin reads. Several columns can come from different relations.
pub(super) fn column(pin: &SqlBoundPin) -> Option<String> {
    let Some(expression) = &pin.expression else {
        return Some(pin.column.clone());
    };
    let mut found = None;
    let single: ControlFlow<()> = visit_expressions_mut(&mut expression.clone(), |expr| {
        if let Expr::Identifier(ident) = expr {
            let name = ident_key(ident);
            if found.get_or_insert_with(|| name.clone()) != &name {
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    });
    found.filter(|_| single.is_continue())
}

/// Write the pin with the base column that the output projects.
pub(super) fn project(pin: &mut SqlBoundPin, column: &str) {
    let Some(expression) = &mut pin.expression else {
        column.clone_into(&mut pin.column);
        return;
    };
    let _: ControlFlow<()> = visit_expressions_mut(expression, |expr| {
        if let Expr::Identifier(ident) = expr {
            *ident = Ident::with_quote('"', column);
        }
        ControlFlow::Continue(())
    });
    *expression = crate::canonical_bound_expr(expression);
}
