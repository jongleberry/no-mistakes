use crate::idents::unwrap_expr;
use sqlparser::ast::{ArrayElemTypeDef, BinaryOperator, DataType, Expr, Value};

pub(in crate::statements) fn scalar_array(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Cast {
            data_type: DataType::Array(array),
            ..
        } => scalar_type(array),
        Expr::Array(array) => array.elem.iter().all(|expr| match unwrap_expr(expr) {
            Expr::Value(value) => !matches!(value.value, Value::Placeholder(_)),
            Expr::Array(_) => scalar_array(expr),
            Expr::BinaryOp { left, op, right } => {
                numeric_op(op) && numeric_scalar(left) && numeric_scalar(right)
            }
            _ => false,
        }),
        _ => false,
    }
}

fn numeric_op(op: &BinaryOperator) -> bool {
    matches!(
        op,
        BinaryOperator::Plus
            | BinaryOperator::Minus
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Modulo
    )
}

fn numeric_scalar(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Value(value) => matches!(value.value, Value::Number(_, _)),
        Expr::BinaryOp { left, op, right } => {
            numeric_op(op) && numeric_scalar(left) && numeric_scalar(right)
        }
        _ => false,
    }
}

fn scalar_type(array: &ArrayElemTypeDef) -> bool {
    match array {
        ArrayElemTypeDef::SquareBracket(data_type, _)
        | ArrayElemTypeDef::Qualified(data_type, _) => match &**data_type {
            DataType::Array(array) => scalar_type(array),
            DataType::Custom(_, _) | DataType::Struct(_, _) | DataType::Tuple(_) => false,
            _ => true,
        },
        _ => false,
    }
}
