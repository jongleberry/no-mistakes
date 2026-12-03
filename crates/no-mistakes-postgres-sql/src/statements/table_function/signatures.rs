use crate::idents::{function_arg_expr, ident_key, unwrap_expr};
use crate::numeric_literal::integer;
use sqlparser::ast::{BinaryOperator, DataType, Expr, FunctionArg, UnaryOperator, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgKind {
    Bool,
    Text,
    SmallInteger,
    Numeric,
    Timestamp,
    Interval,
    Json,
    Jsonb,
    Array,
    Other,
}

pub(super) fn compatible_builtin_args(function: &str, args: &[FunctionArg]) -> bool {
    if function == "generate_series" {
        return compatible_series_args(args);
    }
    let (parameters, required): (&[&str], usize) = match function {
        "jsonb_path_query" | "jsonb_path_query_tz" => (&["target", "path", "vars", "silent"], 2),
        "regexp_matches" | "regexp_split_to_table" => (&["string", "pattern", "flags"], args.len()),
        "json_array_elements"
        | "json_array_elements_text"
        | "json_each"
        | "json_each_text"
        | "jsonb_array_elements"
        | "jsonb_array_elements_text"
        | "jsonb_each"
        | "jsonb_each_text" => (&["from_json"], 1),
        _ => (&[], 0),
    };
    let mut seen = [false; 4];
    args.iter().enumerate().all(|(position, arg)| {
        let Some(index) = parameter_index(arg, position, parameters) else {
            return false;
        };
        if !parameters.is_empty() && std::mem::replace(&mut seen[index], true) {
            return false;
        }
        let Some(expr) = function_arg_expr(arg) else {
            return true;
        };
        if (function, index) == ("generate_subscripts", 1) {
            return subscript_dimension_compatible(expr);
        }
        let Some(kind) = expr_kind(expr) else {
            return true;
        };
        match (function, index) {
            ("generate_subscripts", 0) => kind == ArgKind::Array,
            ("generate_subscripts", 2) => kind == ArgKind::Bool,
            ("string_to_table" | "regexp_split_to_table" | "regexp_matches", _) => {
                kind == ArgKind::Text
            }
            (
                "json_array_elements"
                | "json_array_elements_text"
                | "json_object_keys"
                | "json_each"
                | "json_each_text",
                0,
            ) => kind == ArgKind::Json,
            (
                "jsonb_array_elements"
                | "jsonb_array_elements_text"
                | "jsonb_object_keys"
                | "jsonb_each"
                | "jsonb_each_text"
                | "jsonb_path_query"
                | "jsonb_path_query_tz",
                0,
            ) => kind == ArgKind::Jsonb,
            ("jsonb_path_query" | "jsonb_path_query_tz", 2) => kind == ArgKind::Jsonb,
            ("jsonb_path_query" | "jsonb_path_query_tz", 3) => kind == ArgKind::Bool,
            _ => false,
        }
    }) && seen[..required].iter().all(|present| *present)
}

fn compatible_series_args(args: &[FunctionArg]) -> bool {
    use ArgKind::{Interval, Numeric, Text, Timestamp};

    let signatures: &[&[ArgKind]] = &[
        &[Numeric, Numeric],
        &[Numeric, Numeric, Numeric],
        &[Timestamp, Timestamp, Interval],
        &[Timestamp, Timestamp, Interval, Text],
    ];
    args.iter()
        .all(|arg| matches!(arg, FunctionArg::Unnamed(_)))
        && signatures.iter().any(|signature| {
            signature.len() == args.len()
                && args.iter().zip(*signature).all(|(arg, expected)| {
                    function_arg_expr(arg)
                        .and_then(expr_kind)
                        .is_none_or(|actual| {
                            actual == *expected
                                || (*expected == Numeric && actual == ArgKind::SmallInteger)
                        })
                })
        })
}

fn subscript_dimension_compatible(expr: &Expr) -> bool {
    let (expr, negative) = match unwrap_expr(expr) {
        Expr::UnaryOp {
            op: op @ (UnaryOperator::Plus | UnaryOperator::Minus),
            expr: operand,
        } => (unwrap_expr(operand), *op == UnaryOperator::Minus),
        expr => (expr, false),
    };
    if let Expr::Value(value) = expr {
        if let Value::Number(raw, _) = &value.value {
            return integer(raw).is_ok_and(|value| value <= i32::MAX as u64 + u64::from(negative));
        }
    }
    expr_kind(expr).is_none_or(|kind| kind == ArgKind::SmallInteger)
}

fn parameter_index(arg: &FunctionArg, position: usize, parameters: &[&str]) -> Option<usize> {
    let name = match arg {
        FunctionArg::Unnamed(_) => return (position < 4).then_some(position),
        FunctionArg::Named { name, .. } => name,
        FunctionArg::ExprNamed {
            name: Expr::Identifier(name),
            ..
        } => name,
        FunctionArg::ExprNamed { .. } => return None,
    };
    let name = ident_key(name);
    parameters.iter().position(|parameter| *parameter == name)
}

fn expr_kind(expr: &Expr) -> Option<ArgKind> {
    match unwrap_expr(expr) {
        Expr::Cast { data_type, .. } => type_kind(data_type),
        Expr::TypedString(typed) => type_kind(&typed.data_type),
        Expr::Value(value) => match value.value {
            Value::Boolean(_) => Some(ArgKind::Bool),
            Value::Number(_, _) => Some(ArgKind::Numeric),
            _ => None,
        },
        Expr::Array(_) => Some(ArgKind::Array),
        Expr::Interval(_) => Some(ArgKind::Interval),
        Expr::BinaryOp {
            op:
                BinaryOperator::Eq
                | BinaryOperator::NotEq
                | BinaryOperator::Gt
                | BinaryOperator::Lt
                | BinaryOperator::GtEq
                | BinaryOperator::LtEq,
            ..
        } => Some(ArgKind::Bool),
        _ => None,
    }
}

fn type_kind(data_type: &DataType) -> Option<ArgKind> {
    Some(match data_type {
        DataType::Bool | DataType::Boolean => ArgKind::Bool,
        DataType::Text
        | DataType::CharVarying(_)
        | DataType::CharacterVarying(_)
        | DataType::Varchar(_)
        | DataType::Char(_)
        | DataType::Character(_) => ArgKind::Text,
        DataType::SmallInt(_)
        | DataType::Int2(_)
        | DataType::Int(_)
        | DataType::Integer(_)
        | DataType::Int4(_) => ArgKind::SmallInteger,
        DataType::BigInt(_)
        | DataType::Int8(_)
        | DataType::Numeric(_)
        | DataType::Decimal(_)
        | DataType::Dec(_) => ArgKind::Numeric,
        DataType::Date | DataType::Timestamp(..) => ArgKind::Timestamp,
        DataType::Interval { .. } => ArgKind::Interval,
        DataType::JSON => ArgKind::Json,
        DataType::JSONB => ArgKind::Jsonb,
        DataType::Array(_) => ArgKind::Array,
        DataType::Custom(_, _) => return None,
        _ => ArgKind::Other,
    })
}
