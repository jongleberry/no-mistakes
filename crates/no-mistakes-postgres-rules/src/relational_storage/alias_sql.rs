use super::alias::is_identity;
use no_mistakes_postgres_engine::CatalogColumn;
use no_mistakes_postgres_sql::parse_postgres_expression;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Ident, ObjectNamePart, Value,
};

pub(super) fn column_ident(expression: &Expr) -> Option<Ident> {
    match expression {
        Expr::Nested(inner) => column_ident(inner),
        Expr::Identifier(ident) => Some(ident.clone()),
        Expr::CompoundIdentifier(parts) => parts.last().cloned(),
        _ => None,
    }
}

pub(super) fn unwrap_nested(mut expr: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expr {
        expr = inner;
    }
    expr
}

pub(super) fn function_call_name(function: &Function) -> Option<String> {
    if function.filter.is_some()
        || function.null_treatment.is_some()
        || function.over.is_some()
        || !function.within_group.is_empty()
    {
        return None;
    }
    let ident = match function.name.0.as_slice() {
        [ObjectNamePart::Identifier(name)] => name,
        [ObjectNamePart::Identifier(schema), ObjectNamePart::Identifier(name)]
            if schema.value.eq_ignore_ascii_case("pg_catalog") && schema.quote_style.is_none() =>
        {
            name
        }
        _ => return None,
    };
    ident
        .quote_style
        .is_none()
        .then(|| ident.value.to_ascii_lowercase())
}

pub(super) fn function_expr_args(function: &Function) -> Option<Vec<&Expr>> {
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    if list.duplicate_treatment.is_some() || !list.clauses.is_empty() {
        return None;
    }
    let mut exprs = Vec::with_capacity(list.args.len());
    for arg in &list.args {
        let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = arg else {
            return None;
        };
        exprs.push(expr);
    }
    Some(exprs)
}

pub(super) fn is_null_literal(expr: &Expr) -> bool {
    match unwrap_nested(expr) {
        Expr::Value(value) => matches!(value.value, Value::Null),
        Expr::Cast { expr, .. } => is_null_literal(expr),
        _ => false,
    }
}

pub(super) fn has_uuid_generator(column: &CatalogColumn) -> bool {
    if is_identity(&column.identity) {
        return true;
    }
    let Some(expr) = column
        .default_expression
        .as_deref()
        .and_then(parse_postgres_expression)
    else {
        return false;
    };
    let Expr::Function(function) = unwrap_nested(&expr) else {
        return false;
    };
    let (Some(name), Some(args)) = (function_call_name(function), function_expr_args(function))
    else {
        return false;
    };
    match name.as_str() {
        "gen_random_uuid" => args.is_empty(),
        "uuidv7" => args.len() <= 1,
        _ => false,
    }
}

pub(super) fn strip_check(definition: &str) -> String {
    let trimmed = definition.trim();
    let prefix = "check";
    if trimmed
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    {
        let boundary = trimmed[prefix.len()..].chars().next();
        if boundary.is_some_and(|ch| ch.is_whitespace() || ch == '(') {
            return trimmed[prefix.len()..].trim_start().to_string();
        }
    }
    trimmed.to_string()
}
