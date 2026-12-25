use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, FunctionArguments, Ident, IndexColumn, ObjectName,
    ObjectNamePart,
};

fn unwrap_expr(expr: &Expr) -> &Expr {
    match expr {
        Expr::Nested(inner) => unwrap_expr(inner),
        other => other,
    }
}

/// Function name of a generated-column expression, if the root is a call.
pub fn generated_function(expr: &Expr) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Function(function) => {
            let name = relation_name(&function.name);
            if name.is_empty() {
                None
            } else {
                Some(name)
            }
        }
        _ => None,
    }
}

/// Identifier arguments of a generated-column function, lowercased.
pub fn generated_function_arg_columns(expr: &Expr) -> Vec<String> {
    let Expr::Function(function) = unwrap_expr(expr) else {
        return Vec::new();
    };
    let FunctionArguments::List(list) = &function.args else {
        return Vec::new();
    };
    list.args
        .iter()
        .filter_map(|arg| {
            let expr = match arg {
                FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))
                | FunctionArg::Named {
                    arg: FunctionArgExpr::Expr(expr),
                    ..
                }
                | FunctionArg::ExprNamed {
                    arg: FunctionArgExpr::Expr(expr),
                    ..
                } => expr,
                _ => return None,
            };
            expr_column_name(expr).map(|name| name.to_ascii_lowercase())
        })
        .collect()
}

/// Last identifier in an index column expression, keyed the way PostgreSQL
/// reads it: a quoted name as written, an unquoted name in lower case.
pub fn index_column_name(column: &IndexColumn) -> Option<String> {
    index_column_identifier(column).map(crate::idents::ident_key)
}

pub(crate) fn index_column_identifier(column: &IndexColumn) -> Option<&Ident> {
    expr_column_identifier(&column.column.expr)
}

/// Relation name: the last identifier, not a schema qualifier.
pub fn relation_name(name: &ObjectName) -> String {
    name.0
        .iter()
        .rev()
        .find_map(|part| match part {
            ObjectNamePart::Identifier(ident) => Some(ident.value.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn expr_column_name(expr: &Expr) -> Option<String> {
    expr_column_identifier(expr).map(|ident| ident.value.clone())
}

fn expr_column_identifier(expr: &Expr) -> Option<&Ident> {
    match unwrap_expr(expr) {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    }
}
