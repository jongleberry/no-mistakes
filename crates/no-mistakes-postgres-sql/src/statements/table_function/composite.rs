use crate::idents::{function_arg_expr, ident_key, object_name_ident, unwrap_expr};
use sqlparser::ast::{DataType, Expr, TableFactor};

pub(in crate::statements) fn explicit_composite_unnest_array(factor: &TableFactor) -> bool {
    let array = match factor {
        TableFactor::Table {
            name,
            args: Some(args),
            ..
        } if object_name_ident(name).is_some_and(|name| ident_key(name) == "unnest") => {
            args.args.first().and_then(function_arg_expr)
        }
        TableFactor::Function { name, args, .. }
            if object_name_ident(name).is_some_and(|name| ident_key(name) == "unnest") =>
        {
            args.first().and_then(function_arg_expr)
        }
        TableFactor::UNNEST { array_exprs, .. } => array_exprs.first(),
        _ => None,
    };
    array.is_some_and(explicit_composite_array)
}

pub(in crate::statements) fn explicit_composite_array(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::Array(array) => array.elem.iter().any(|expr| match unwrap_expr(expr) {
            Expr::Cast { data_type, .. } => matches!(
                data_type,
                DataType::Custom(_, _) | DataType::Struct(_, _) | DataType::Tuple(_)
            ),
            Expr::Array(_) => explicit_composite_array(expr),
            _ => false,
        }),
        _ => false,
    }
}
