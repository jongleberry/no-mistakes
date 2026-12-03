use crate::idents::{function_arg_expr, ident_key, unwrap_expr};
use sqlparser::ast::{BinaryOperator, DataType, Expr, FunctionArg, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgKind {
    Bool,
    Text,
    Numeric,
    Timestamp,
    Interval,
    Json,
    Jsonb,
    Array,
    Other,
}

pub(super) fn compatible_builtin_args(function: &str, args: &[FunctionArg]) -> bool {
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
        let Some(kind) = function_arg_expr(arg).and_then(expr_kind) else {
            return true;
        };
        match (function, index) {
            ("generate_series", 0 | 1) => matches!(kind, ArgKind::Numeric | ArgKind::Timestamp),
            ("generate_series", 2) => matches!(kind, ArgKind::Numeric | ArgKind::Interval),
            ("generate_series", 3) => kind == ArgKind::Text,
            ("generate_subscripts", 0) => kind == ArgKind::Array,
            ("generate_subscripts", 1) => kind == ArgKind::Numeric,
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
        | DataType::Int4(_)
        | DataType::BigInt(_)
        | DataType::Int8(_)
        | DataType::Numeric(_)
        | DataType::Decimal(_)
        | DataType::Dec(_)
        | DataType::Real
        | DataType::Float4
        | DataType::DoublePrecision
        | DataType::Float8
        | DataType::Float(_) => ArgKind::Numeric,
        DataType::Date | DataType::Timestamp(..) => ArgKind::Timestamp,
        DataType::Interval { .. } => ArgKind::Interval,
        DataType::JSON => ArgKind::Json,
        DataType::JSONB => ArgKind::Jsonb,
        DataType::Array(_) => ArgKind::Array,
        DataType::Custom(_, _) => return None,
        _ => ArgKind::Other,
    })
}
