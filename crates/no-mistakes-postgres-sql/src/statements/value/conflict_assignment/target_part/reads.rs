//! What one subscript expression reads that may differ on a replay. A form that
//! is not listed here is unproven.
use super::super::super::{from_expr_at, function_arg_exprs, PlaceholderPositions};
use crate::idents::ident_key;
use crate::statement_facts::{SqlSubscriptRead, SqlValueForm};
use sqlparser::ast::{AccessExpr, BinaryOperator, DataType, Expr, Subscript, UnaryOperator};

pub(super) fn of(
    expr: &Expr,
    positions: PlaceholderPositions<'_>,
    found: &mut Vec<SqlSubscriptRead>,
) {
    match expr {
        Expr::Nested(inner) => of(inner, positions, found),
        Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            expr,
        } => of(expr, positions, found),
        Expr::BinaryOp {
            left,
            op:
                BinaryOperator::Plus
                | BinaryOperator::Minus
                | BinaryOperator::Multiply
                | BinaryOperator::Divide
                | BinaryOperator::Modulo,
            right,
        } => {
            of(left, positions, found);
            of(right, positions, found);
        }
        Expr::Cast {
            expr: inner,
            data_type,
            ..
        } if is_integer(data_type) => of(inner, positions, found),
        Expr::CompoundFieldAccess { root, access_chain } => {
            access(expr, root, access_chain, positions, found);
        }
        Expr::Function(function)
            if matches!(
                from_expr_at(expr, positions),
                SqlValueForm::Coalesce { .. }
                    | SqlValueForm::Greatest { .. }
                    | SqlValueForm::Least { .. }
            ) =>
        {
            for argument in function_arg_exprs(function) {
                of(argument, positions, found);
            }
        }
        _ => leaf(expr, positions, found),
    }
}

/// A value, a name, or a call.
fn leaf(expr: &Expr, positions: PlaceholderPositions<'_>, found: &mut Vec<SqlSubscriptRead>) {
    let read = match from_expr_at(expr, positions) {
        SqlValueForm::Literal | SqlValueForm::Null | SqlValueForm::Excluded { .. } => return,
        SqlValueForm::SelfRef { column } => target(match expr {
            Expr::Identifier(ident) => ident_key(ident),
            Expr::CompoundIdentifier(parts) => parts.last().map(ident_key).unwrap_or(column),
            _ => column,
        }),
        SqlValueForm::Volatile { name } => SqlSubscriptRead::Volatile { name },
        SqlValueForm::Placeholder => SqlSubscriptRead::Bind,
        _ => unproven(expr),
    };
    found.push(read);
}

/// `EXCLUDED.a[1]`, `t.a[1]` and `a[1]`: an element is as stable as the column it
/// comes from and its own subscripts.
fn access(
    expr: &Expr,
    root: &Expr,
    chain: &[AccessExpr],
    positions: PlaceholderPositions<'_>,
    found: &mut Vec<SqlSubscriptRead>,
) {
    let mut rest = chain;
    match (root, chain) {
        (Expr::Identifier(table), [AccessExpr::Dot(Expr::Identifier(column)), tail @ ..]) => {
            if ident_key(table) != "excluded" {
                found.push(target(ident_key(column)));
            }
            rest = tail;
        }
        _ => of(root, positions, found),
    }
    for step in rest {
        match step {
            AccessExpr::Dot(Expr::Identifier(_)) => {}
            AccessExpr::Dot(_) => found.push(unproven(expr)),
            AccessExpr::Subscript(Subscript::Index { index }) => of(index, positions, found),
            AccessExpr::Subscript(Subscript::Slice {
                lower_bound,
                upper_bound,
                stride,
            }) => {
                for bound in [lower_bound, upper_bound, stride].into_iter().flatten() {
                    of(bound, positions, found);
                }
            }
        }
    }
}

fn is_integer(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Int(None)
            | DataType::Int2(None)
            | DataType::Int4(None)
            | DataType::Int8(None)
            | DataType::Integer(None)
            | DataType::SmallInt(None)
            | DataType::BigInt(None)
    )
}

fn target(column: String) -> SqlSubscriptRead {
    SqlSubscriptRead::Target {
        column,
        assigned: false,
    }
}

fn unproven(expr: &Expr) -> SqlSubscriptRead {
    SqlSubscriptRead::Unproven {
        text: Some(expr.to_string()),
    }
}
