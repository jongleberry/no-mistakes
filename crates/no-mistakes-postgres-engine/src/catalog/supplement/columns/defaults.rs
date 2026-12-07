use crate::catalog::{normalize_expression, parse_postgres_expression};
use sqlparser::ast::{CastKind, Expr, Value};

pub(super) fn comparison_expression(
    value: &Option<String>,
    data_type: Option<&str>,
) -> Option<String> {
    let value = value.as_deref()?;
    if let Some(literal) = data_type.and_then(|data_type| untyped_default_literal(value, data_type))
    {
        return Some(normalize_expression(&literal.to_string()));
    }
    Some(normalize_expression(value))
}

fn untyped_default_literal(value: &str, column_type: &str) -> Option<Expr> {
    if column_type.contains('"') {
        return None;
    }
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = unwrap_nested(parse_postgres_expression(value)?)
    else {
        return None;
    };
    let literal = unwrap_nested(*expr);
    let cast_type = data_type.to_string();
    // Keep explicit modifier or quoted casts because they can truncate or select custom types.
    if cast_type.contains(['(', '"']) {
        return None;
    }
    (matches!(&literal, Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_)))
        && default_cast_matches_column(&cast_type, column_type))
    .then_some(literal)
}

fn default_cast_matches_column(cast_type: &str, column_type: &str) -> bool {
    let base = strip_type_modifier(column_type).to_ascii_lowercase();
    let cast = cast_type.trim().to_ascii_lowercase();
    if matches!(cast.as_str(), "char" | "character") {
        return false;
    }
    cast == base
        || (cast == "varchar" && base == "character varying")
        || (cast == "bpchar" && base == "character")
}

fn strip_type_modifier(column_type: &str) -> &str {
    let trimmed = column_type.trim();
    let Some((prefix, rest)) = trimmed.split_once('(') else {
        return trimmed;
    };
    if rest.trim_end().ends_with(')') {
        prefix.trim_end()
    } else {
        trimmed
    }
}

fn unwrap_nested(mut expr: Expr) -> Expr {
    while let Expr::Nested(inner) = expr {
        expr = *inner;
    }
    expr
}
