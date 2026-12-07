use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments};

pub(super) fn strip_custom_function_parens(func: &Function) -> Expr {
    let mut cloned = func.clone();
    if let FunctionArguments::List(list) = &mut cloned.args {
        for arg in &mut list.args {
            if let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg {
                *expr = strip_nested(expr);
            }
        }
    }
    Expr::Function(cloned)
}

fn strip_nested(expr: &Expr) -> Expr {
    let expr = super::casts::unnest(expr);
    match expr {
        Expr::BinaryOp { left, op, right } => Expr::BinaryOp {
            left: Box::new(wrap_if_binary(strip_nested(left))),
            op: op.clone(),
            right: Box::new(wrap_if_binary(strip_nested(right))),
        },
        Expr::UnaryOp { op, expr } => Expr::UnaryOp {
            op: *op,
            expr: Box::new(wrap_if_binary(strip_nested(expr))),
        },
        Expr::IsNull(inner) => Expr::IsNull(Box::new(wrap_if_binary(strip_nested(inner)))),
        Expr::IsNotNull(inner) => Expr::IsNotNull(Box::new(wrap_if_binary(strip_nested(inner)))),
        Expr::Cast {
            kind,
            expr,
            data_type,
            format,
        } => Expr::Cast {
            kind: kind.clone(),
            expr: Box::new(wrap_if_binary(strip_nested(expr))),
            data_type: data_type.clone(),
            format: format.clone(),
        },
        Expr::Function(func) => strip_custom_function_parens(func),
        other => other.clone(),
    }
}

pub(super) fn wrap_if_binary(expr: Expr) -> Expr {
    if matches!(
        expr,
        Expr::BinaryOp { .. }
            | Expr::UnaryOp { .. }
            | Expr::In { .. }
            | Expr::AnyOp { .. }
            | Expr::AllOp { .. }
            | Expr::IsNull(_)
            | Expr::IsNotNull(_)
    ) {
        Expr::Nested(Box::new(expr))
    } else {
        expr
    }
}

pub(super) fn is_builtin_text_function(func: &Function) -> bool {
    let Some(name) = builtin_fn_name(func) else {
        return false;
    };
    matches!(
        name.as_str(),
        "lower"
            | "upper"
            | "initcap"
            | "btrim"
            | "ltrim"
            | "rtrim"
            | "trim"
            | "substring"
            | "substr"
            | "left"
            | "right"
            | "replace"
            | "regexp_replace"
            | "coalesce"
            | "nullif"
            | "concat"
            | "length"
            | "char_length"
            | "character_length"
            | "octet_length"
            | "bit_length"
            | "strpos"
            | "position"
    )
}

pub(super) fn is_string_function<'a>(
    func: &Function,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    let Some(name) = builtin_fn_name(func) else {
        return false;
    };
    let returns_string = matches!(
        name.as_str(),
        "lower"
            | "upper"
            | "initcap"
            | "btrim"
            | "ltrim"
            | "rtrim"
            | "trim"
            | "substring"
            | "substr"
            | "left"
            | "right"
            | "replace"
            | "regexp_replace"
            | "coalesce"
            | "nullif"
            | "concat"
    );
    if !returns_string {
        return false;
    }
    let FunctionArguments::List(list) = &func.args else {
        return false;
    };
    list.args.iter().any(|arg| match arg {
        FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) => {
            super::casts::is_matching_string_expr(e, column_type)
        }
        _ => false,
    })
}

fn builtin_fn_name(func: &Function) -> Option<String> {
    match func.name.0.as_slice() {
        [part] => part
            .as_ident()
            .map(|ident| ident.value.to_ascii_lowercase()),
        [schema, part]
            if schema
                .as_ident()
                .is_some_and(|ident| ident_key(ident) == "pg_catalog") =>
        {
            part.as_ident()
                .map(|ident| ident.value.to_ascii_lowercase())
        }
        _ => None,
    }
}
