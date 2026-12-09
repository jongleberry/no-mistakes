use crate::idents::unwrap_expr;
use crate::statements::keyed_lookups::expr_norm::is_proven_boolean;
use sqlparser::ast::{DataType, Expr, Value};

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
        expr @ Expr::BinaryOp { .. } => is_proven_boolean(expr),
        Expr::Value(value) => matches!(value.value, Value::Boolean(_)),
        _ => false,
    }
}
