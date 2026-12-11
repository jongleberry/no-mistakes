use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions_mut;
use sqlparser::ast::{Expr, Value};
use std::ops::ControlFlow;

// PostgreSQL reprints originally untyped literals with their resolved type:
// a migration written `state <> 'paid'` is read back through pg_get_expr as
// `state <> 'paid'::invoice_state`. In this directional comparison — a
// migration against a database built from it — a cast wrapping a bare literal
// can only be such a reprint artifact, so strip it before comparing.
fn strip_literal_casts(expr: &mut Expr) {
    for _ in 0..4 {
        let mut stripped = false;
        let _ = visit_expressions_mut(&mut *expr, |node| {
            if matches!(node, Expr::Cast { .. }) {
                let taken = std::mem::replace(node, Expr::Value(Value::Null.into()));
                if let Expr::Cast { expr: inner, .. } = &taken {
                    if matches!(**inner, Expr::Value(_)) {
                        let Expr::Cast { expr: inner, .. } = taken else {
                            unreachable!("matched cast");
                        };
                        *node = *inner;
                        stripped = true;
                        return ControlFlow::<()>::Continue(());
                    }
                }
                *node = taken;
            }
            ControlFlow::Continue(())
        });
        if !stripped {
            break;
        }
    }
}

pub(crate) fn normalize_predicate_expression(expression: &str) -> String {
    let separated = no_mistakes_postgres_sql::separate_trailing_sign_operators(expression);
    no_mistakes_postgres_sql::parse_postgres_expression(&separated)
        .map(|mut expression| {
            strip_literal_casts(&mut expression);
            super::normalize_parsed_expression(expression)
        })
        .unwrap_or_else(|| super::normalize_sql_display(&separated))
}
