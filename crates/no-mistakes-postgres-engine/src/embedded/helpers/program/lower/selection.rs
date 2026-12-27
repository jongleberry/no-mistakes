//! Nested returned selections whose leaves are complete SQL.
//!
//! A switch arm may return a ternary or a total if/else, and those may nest,
//! only when every leaf is a literal or tagged template. A call, a parameter,
//! or any other non-SQL leaf rejects the arm. The executor still stops at
//! [`MAX_EMBEDDED_SQL_VARIANTS`](crate::embedded::MAX_EMBEDDED_SQL_VARIANTS).

use super::super::Expr;
use super::{expr, Scope};
use oxc_ast::ast::Statement;
use oxc_span::{GetSpan, Span};

/// `true` when every leaf is complete SQL and every test is decidable.
pub(in crate::embedded::helpers::program) fn completes(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(_) | Expr::Sql(..) | Expr::RawSql(..) => true,
        Expr::Cond(test, then, otherwise) => {
            decidable(test) && completes(then) && completes(otherwise)
        }
        _ => false,
    }
}

/// Tests the executor can fork without running a call.
fn decidable(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Undefined
        | Expr::Num
        | Expr::Number(_)
        | Expr::Lit(_) => true,
        Expr::Not(inner) => decidable(inner),
        Expr::Eq(left, right, _, _) | Expr::And(left, right) | Expr::Or(left, right) => {
            decidable(left) && decidable(right)
        }
        Expr::Member(object, _) => decidable(object),
        Expr::Array(items) => items.iter().all(decidable),
        _ => false,
    }
}

/// One returned selection, unwrapping a single block.
///
/// `if` / `else if` / `else` become [`Expr::Cond`] when every branch returns
/// a selection. A missing branch or a non-SQL leaf is `None`.
pub(super) fn returned(
    scope: &mut Scope<'_, '_>,
    statements: &[Statement<'_>],
) -> Option<(Expr, Span)> {
    let statements = match statements {
        [Statement::BlockStatement(block)] => block.body.as_slice(),
        other => other,
    };
    match statements {
        [Statement::ReturnStatement(ret)] => {
            let argument = ret.argument.as_ref()?;
            let value = super::template::returned_text(scope, argument)
                .unwrap_or_else(|| expr::lower(scope, argument));
            completes(&value).then_some((value, argument.span()))
        }
        [Statement::IfStatement(ifs)] => {
            let test = expr::lower(scope, &ifs.test);
            if !decidable(&test) {
                return None;
            }
            let (then, _) = returned(scope, std::slice::from_ref(&ifs.consequent))?;
            let alternate = ifs.alternate.as_ref()?;
            let (otherwise, _) = returned(scope, std::slice::from_ref(alternate))?;
            Some((
                Expr::Cond(Box::new(test), Box::new(then), Box::new(otherwise)),
                ifs.span(),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
