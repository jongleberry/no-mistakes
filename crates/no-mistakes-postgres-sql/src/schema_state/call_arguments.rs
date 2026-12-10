use super::pg_type::format_type_reference;
use crate::idents::ident_key;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgOperator, FunctionArguments, Value,
};
use std::collections::BTreeMap;

mod count;
pub(crate) use count::{count_star, unsupported_count_syntax};

pub(crate) fn named_argument_label_addresses(
    args: &[FunctionArg],
) -> impl Iterator<Item = usize> + '_ {
    args.iter().filter_map(|arg| match arg {
        FunctionArg::ExprNamed {
            name,
            operator: FunctionArgOperator::RightArrow | FunctionArgOperator::Assignment,
            ..
        } => Some(std::ptr::from_ref(name).addr()),
        _ => None,
    })
}

pub(crate) fn known_signature(
    call: &Function,
    columns: &BTreeMap<String, String>,
) -> Option<Vec<String>> {
    known_signature_with_casts(call, columns, &BTreeMap::new())
}

pub(in crate::schema_state) fn known_signature_with_casts(
    call: &Function,
    columns: &BTreeMap<String, String>,
    cast_types: &BTreeMap<String, String>,
) -> Option<Vec<String>> {
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    inferred_argument_types(&args.args, columns, cast_types)
}

pub(crate) fn known_argument_types(
    args: &[FunctionArg],
    columns: &BTreeMap<String, String>,
) -> Option<Vec<String>> {
    inferred_argument_types(args, columns, &BTreeMap::new())
}

fn inferred_argument_types(
    args: &[FunctionArg],
    columns: &BTreeMap<String, String>,
    cast_types: &BTreeMap<String, String>,
) -> Option<Vec<String>> {
    args.iter()
        .map(|arg| {
            let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
                return None;
            };
            argument_type(expr, columns, cast_types)
        })
        .collect()
}

fn argument_type(
    expr: &Expr,
    columns: &BTreeMap<String, String>,
    cast_types: &BTreeMap<String, String>,
) -> Option<String> {
    let cast_type = |data_type| {
        let authored = format_type_reference(data_type);
        cast_types.get(&authored).cloned().unwrap_or(authored)
    };
    match crate::idents::unwrap_expr(expr) {
        Expr::Cast { data_type, .. } => Some(cast_type(data_type)),
        Expr::TypedString(typed) => Some(cast_type(&typed.data_type)),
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
