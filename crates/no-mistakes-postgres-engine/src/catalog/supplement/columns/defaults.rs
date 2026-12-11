use crate::catalog::expressions::{normalize_parsed_expression, normalize_sql_display};
use crate::catalog::parse_postgres_expression;
use no_mistakes_postgres_sql::separate_trailing_sign_operators;
use sqlparser::ast::{CastKind, Expr, Value};

pub(super) fn equivalent(
    known: &Option<String>,
    observed: &Option<String>,
    matching_type: Option<&str>,
    uncertain_observed_type: Option<&str>,
) -> bool {
    let (known, untyped_known) = comparison_expression(known, matching_type);
    let known = untyped_known.or(known);
    let (observed, untyped) =
        comparison_expression(observed, matching_type.or(uncertain_observed_type));
    if uncertain_observed_type.is_some() {
        known == observed || untyped.is_some_and(|literal| known.as_ref() == Some(&literal))
    } else {
        known == untyped.or(observed)
    }
}

fn comparison_expression(
    value: &Option<String>,
    data_type: Option<&str>,
) -> (Option<String>, Option<String>) {
    let Some(value) = value else {
        return (None, None);
    };
    let separated = separate_trailing_sign_operators(value);
    let Some(expression) = parse_postgres_expression(&separated) else {
        return (Some(normalize_sql_display(&separated)), None);
    };
    let untyped = data_type
        .and_then(|data_type| untyped_default_literal(&expression, data_type))
        .map(|literal| normalize_sql_display(&literal.to_string()));
    (Some(normalize_parsed_expression(expression)), untyped)
}

fn untyped_default_literal<'a>(value: &'a Expr, column_type: &str) -> Option<&'a Expr> {
    if column_type.contains('"') {
        return None;
    }
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = unwrap_nested(value)
    else {
        return None;
    };
    let literal = unwrap_nested(expr);
    let cast_type = data_type.to_string();
    // Keep explicit modifier or quoted casts because they can truncate or select custom types.
    if cast_type.contains(['(', '"']) {
        return None;
    }
    (matches!(literal, Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_)))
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

fn unwrap_nested(mut expr: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expr {
        expr = inner;
    }
    expr
}
