use super::pg_type::format_function_type;
use crate::idents::ident_key;
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Value};
use std::collections::BTreeMap;

pub(crate) fn known_signature(
    call: &Function,
    columns: &BTreeMap<String, String>,
) -> Option<Vec<String>> {
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    known_argument_types(&args.args, columns)
}

pub(crate) fn known_argument_types(
    args: &[FunctionArg],
    columns: &BTreeMap<String, String>,
) -> Option<Vec<String>> {
    args.iter()
        .map(|arg| {
            let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
                return None;
            };
            argument_type(expr, columns)
        })
        .collect()
}

fn argument_type(expr: &Expr, columns: &BTreeMap<String, String>) -> Option<String> {
    match crate::idents::unwrap_expr(expr) {
        Expr::Cast { data_type, .. } => Some(format_function_type(data_type)),
        Expr::TypedString(typed) => Some(format_function_type(&typed.data_type)),
        Expr::Identifier(column) => columns.get(&ident_key(column)).cloned(),
        Expr::Value(value) => match &value.value {
            Value::Placeholder(position) => columns.get(position).cloned(),
            Value::Boolean(_) => Some("boolean".into()),
            Value::Number(number, _) if number.parse::<i32>().is_ok() => Some("integer".into()),
            Value::Number(number, _) if number.parse::<i64>().is_ok() => Some("bigint".into()),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests;
