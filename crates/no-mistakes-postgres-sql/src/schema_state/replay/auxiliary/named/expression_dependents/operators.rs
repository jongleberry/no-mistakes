use crate::idents::{ident_key, unwrap_expr};
use crate::schema_state::SchemaColumn;
use sqlparser::ast::{BinaryOperator as Op, Expr, UnaryOperator, Value};

pub(super) fn overloadable(expr: &Expr) -> bool {
    match expr {
        Expr::BinaryOp { op, .. } => !matches!(op, Op::And | Op::Or),
        Expr::UnaryOp { op, .. } => !matches!(op, UnaryOperator::Not),
        // PostgreSQL resolves these predicates through comparison or pattern
        // operators even when the AST has no explicit operator child.
        Expr::IsDistinctFrom(left, right) | Expr::IsNotDistinctFrom(left, right) => {
            // A bare NULL on either side turns distinctness into a null test.
            [left.as_ref(), right.as_ref()].into_iter().all(|operand| {
                !matches!(unwrap_expr(operand), Expr::Value(value) if matches!(&value.value, Value::Null))
            })
        }
        Expr::Like { .. }
        | Expr::ILike { .. }
        | Expr::SimilarTo { .. }
        | Expr::Between { .. }
        | Expr::In { .. }
        | Expr::AnyOp { .. }
        | Expr::AllOp { .. } => true,
        _ => false,
    }
}

// Only exact int4 signatures are guaranteed to win with pg_catalog first.
// A domain or an implicit coercion could select a different overload.
pub(super) fn builtin_check(expr: &Expr, columns: &[SchemaColumn]) -> bool {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: Op::And | Op::Or,
            right,
        } => builtin_check(left, columns) && builtin_check(right, columns),
        Expr::BinaryOp {
            left,
            op: Op::Eq | Op::NotEq | Op::Gt | Op::GtEq | Op::Lt | Op::LtEq,
            right,
        } => integer(left, columns) && integer(right, columns),
        Expr::IsNull(value) | Expr::IsNotNull(value) => {
            matches!(unwrap_expr(value), Expr::Identifier(_)) || integer(value, columns)
        }
        Expr::UnaryOp {
            op: UnaryOperator::Not,
            expr,
        } => builtin_check(expr, columns),
        _ => false,
    }
}

fn integer(expr: &Expr, columns: &[SchemaColumn]) -> bool {
    match unwrap_expr(expr) {
        Expr::Identifier(id) => {
            let name = ident_key(id);
            columns.iter().any(|col| {
                col.name == name
                    && col.catalog_builtin
                    && matches!(
                        col.data_type.as_str(),
                        "integer" | "int" | "int4" | "pg_catalog.int4"
                    )
                    && col.type_uncertainty.is_none()
                    && col.domain_type.is_none()
                    && col.enum_type.is_none()
            })
        }
        Expr::Value(v) => matches!(&v.value, Value::Number(n, _) if n.parse::<i32>().is_ok()),
        Expr::BinaryOp {
            left,
            op: Op::Plus | Op::Minus | Op::Multiply | Op::Divide | Op::Modulo,
            right,
        } => integer(left, columns) && integer(right, columns),
        Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus,
            expr,
        } => integer(expr, columns),
        _ => false,
    }
}
