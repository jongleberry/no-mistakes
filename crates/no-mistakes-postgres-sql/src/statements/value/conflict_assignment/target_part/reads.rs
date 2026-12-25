//! What one subscript expression reads that may differ on a replay. A form that
//! is not listed here is unproven.
use super::super::super::{from_expr_at, function_arg_exprs, PlaceholderPositions};
use super::super::volatile_calls;
use super::TargetNames;
use crate::statement_facts::{SqlSubscriptRead, SqlValueForm};
use sqlparser::ast::{AccessExpr, BinaryOperator, DataType, Expr, Subscript, UnaryOperator};

pub(super) fn of(
    expr: &Expr,
    positions: PlaceholderPositions<'_>,
    names: &TargetNames,
    found: &mut Vec<SqlSubscriptRead>,
) {
    match expr {
        Expr::Nested(inner) => of(inner, positions, names, found),
        Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            expr,
        } => of(expr, positions, names, found),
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
            of(left, positions, names, found);
            of(right, positions, names, found);
        }
        Expr::Cast {
            expr: inner,
            data_type,
            ..
        } if is_integer(data_type) => of(inner, positions, names, found),
        Expr::CompoundFieldAccess { root, access_chain } => {
            access(expr, root, access_chain, positions, names, found);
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
                of(argument, positions, names, found);
            }
        }
        _ => leaf(expr, positions, names, found),
    }
}

/// A value, a name, or a call.
fn leaf(
    expr: &Expr,
    positions: PlaceholderPositions<'_>,
    names: &TargetNames,
    found: &mut Vec<SqlSubscriptRead>,
) {
    let form = from_expr_at(expr, positions);
    // Only a name has these two forms.
    let is_name = matches!(
        form,
        SqlValueForm::SelfRef { .. } | SqlValueForm::Excluded { .. }
    );
    match expr {
        Expr::Identifier(ident) if is_name => return names.read(&[ident], found),
        Expr::CompoundIdentifier(parts) if is_name => {
            return names.read(&parts.iter().collect::<Vec<_>>(), found)
        }
        _ => {}
    }
    let read = match form {
        SqlValueForm::Literal | SqlValueForm::Null => return,
        SqlValueForm::Volatile { name } => SqlSubscriptRead::Volatile { name },
        SqlValueForm::Placeholder => SqlSubscriptRead::Bind,
        _ => {
            // The volatility check reads calls, so find the ones inside first.
            volatile_calls::within(expr, positions, &mut |name| {
                found.push(SqlSubscriptRead::Volatile { name });
            });
            unproven(expr)
        }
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
    names: &TargetNames,
    found: &mut Vec<SqlSubscriptRead>,
) {
    let mut rest = chain;
    match root {
        // The dotted names before the first bracket are one column name.
        Expr::Identifier(first) => {
            let mut parts = vec![first];
            while let [AccessExpr::Dot(Expr::Identifier(part)), tail @ ..] = rest {
                parts.push(part);
                rest = tail;
            }
            names.read(&parts, found);
        }
        _ => of(root, positions, names, found),
    }
    for step in rest {
        match step {
            AccessExpr::Dot(Expr::Identifier(_)) => {}
            AccessExpr::Dot(_) => found.push(unproven(expr)),
            AccessExpr::Subscript(Subscript::Index { index }) => of(index, positions, names, found),
            AccessExpr::Subscript(Subscript::Slice {
                lower_bound,
                upper_bound,
                stride,
            }) => {
                for bound in [lower_bound, upper_bound, stride].into_iter().flatten() {
                    of(bound, positions, names, found);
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

fn unproven(expr: &Expr) -> SqlSubscriptRead {
    SqlSubscriptRead::Unproven {
        text: Some(expr.to_string()),
    }
}
