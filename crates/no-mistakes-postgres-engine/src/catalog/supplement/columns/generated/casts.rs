use sqlparser::ast::{DataType, Expr, Value};

const IMPLICIT_TYPES: &[&str] = &[
    "integer",
    "int",
    "int4",
    "bigint",
    "int8",
    "numeric",
    "decimal",
    "real",
    "float4",
    "double precision",
    "float8",
    "text",
];

pub(super) fn is_implicit_catalog_cast(inner: &Expr, data_type: &DataType) -> bool {
    let cast_type = data_type.to_string();
    if cast_type.contains(['(', '"']) {
        return false;
    }
    let base = cast_type.trim().to_ascii_lowercase();
    if matches!(
        unwrap_nested(inner),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    ) {
        return !matches!(base.as_str(), "char" | "character");
    }
    IMPLICIT_TYPES.contains(&base.as_str())
}

pub(super) fn unwrap_nested(mut expr: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expr {
        expr = inner;
    }
    expr
}
