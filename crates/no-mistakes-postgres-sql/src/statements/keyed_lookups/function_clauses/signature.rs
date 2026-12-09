use crate::idents::unwrap_expr;
use sqlparser::ast::{BinaryOperator, DataType, Expr, Value};

pub(super) fn incompatible_aggregate_argument(name: &str, expr: &Expr) -> bool {
    if !matches!(name, "sum" | "min" | "max") {
        return false;
    }
    match unwrap_expr(expr) {
        Expr::Cast { data_type, .. } => match data_type {
            DataType::Bool | DataType::Boolean => true,
            DataType::Text
            | DataType::CharVarying(_)
            | DataType::CharacterVarying(_)
            | DataType::Varchar(_) => name == "sum",
            _ => false,
        },
        Expr::BinaryOp { left, op, right } => {
            is_comparison(op) && !user_typed_operand(left) && !user_typed_operand(right)
        }
        Expr::Value(value) => matches!(value.value, Value::Boolean(_)),
        _ => false,
    }
}

fn is_comparison(op: &BinaryOperator) -> bool {
    matches!(
        op,
        BinaryOperator::Eq
            | BinaryOperator::NotEq
            | BinaryOperator::Gt
            | BinaryOperator::Lt
            | BinaryOperator::GtEq
            | BinaryOperator::LtEq
    )
}

/// A comparison reads as boolean unless an operand is explicitly cast to a user-defined type,
/// whose operator may return anything. Operands of unknown type (columns, VALUES) stay boolean
/// so a declared `sum(boolean)` is not mistaken for the builtin aggregate.
fn user_typed_operand(expr: &Expr) -> bool {
    matches!(
        unwrap_expr(expr),
        Expr::Cast {
            data_type: DataType::Custom(..),
            ..
        }
    )
}
