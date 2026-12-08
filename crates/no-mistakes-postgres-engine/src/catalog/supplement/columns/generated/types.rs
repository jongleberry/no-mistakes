use super::casts::unwrap_nested;
use sqlparser::ast::{Expr, Value};

pub(super) fn max_numeric_type(left: Option<&str>, right: Option<&str>) -> Option<&'static str> {
    let rank = numeric_rank(left?)?.max(numeric_rank(right?)?);
    Some(match rank {
        1 => "smallint",
        2 => "integer",
        3 => "bigint",
        4 => "numeric",
        5 => "real",
        _ => "double precision",
    })
}

pub(super) fn is_string_literal(expr: &Expr) -> bool {
    matches!(
        unwrap_nested(expr),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    )
}

pub(super) fn is_non_text_string_type(ty: &str) -> bool {
    matches!(
        normalize_base_type(ty).as_str(),
        "character varying" | "varchar" | "character" | "bpchar" | "char"
    )
}

pub(super) fn is_scalar_string_expr(expr: &Expr, infer: &impl Fn(&Expr) -> Option<String>) -> bool {
    is_string_literal(expr)
        || infer(expr)
            .as_deref()
            .is_some_and(|ty| normalize_base_type(ty) == "text" || is_non_text_string_type(ty))
}

pub(super) fn is_varchar_type(ty: &str) -> bool {
    matches!(
        normalize_base_type(ty).as_str(),
        "character varying" | "varchar"
    )
}

pub(super) fn is_widening(from: &str, to: &str) -> bool {
    (is_varchar_type(from) && normalize_base_type(to) == "text")
        || matches!(
            (numeric_rank(from), numeric_rank(to)),
            (Some(l), Some(r)) if l < r
        )
}

pub(super) fn same_canonical_type(left: &str, right: &str) -> bool {
    left == right
        || numeric_rank(left).is_some_and(|rank| numeric_rank(right) == Some(rank))
        || (left == "varchar" && right == "character varying")
        || (left == "character varying" && right == "varchar")
        || (left == "bpchar" && right == "character")
        || (left == "character" && right == "bpchar")
}

pub(super) fn normalize_base_type(ty: &str) -> String {
    let trimmed = ty.trim().to_ascii_lowercase();
    if trimmed.contains('[') || trimmed.ends_with(" array") {
        return trimmed;
    }
    trimmed
        .split('(')
        .next()
        .unwrap_or(&trimmed)
        .trim()
        .to_string()
}

fn numeric_rank(ty: &str) -> Option<u8> {
    match normalize_base_type(ty).as_str() {
        "smallint" | "int2" => Some(1),
        "integer" | "int" | "int4" => Some(2),
        "bigint" | "int8" => Some(3),
        "numeric" | "decimal" => Some(4),
        "real" | "float4" => Some(5),
        "double precision" | "float8" => Some(6),
        _ => None,
    }
}
