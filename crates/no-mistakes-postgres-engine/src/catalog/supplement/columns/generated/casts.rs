use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{BinaryOperator, CastKind, DataType, Expr, Value};

pub(super) fn unwrap_nested(mut expr: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expr {
        expr = inner;
    }
    expr
}

pub(super) fn canonical_cast_type(data_type: &DataType) -> Option<String> {
    let cast_type = data_type.to_string();
    if cast_type.contains(['(', '"']) {
        return None;
    }
    Some(normalize_base_type(&cast_type))
}

pub(super) fn is_string_literal_cast(inner: &Expr, data_type: &DataType) -> bool {
    let Some(base) = canonical_cast_type(data_type) else {
        return false;
    };
    matches!(
        unwrap_nested(inner),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    ) && !matches!(base.as_str(), "char" | "character")
}

pub(super) fn strip_matching_cast<'a>(
    known: &Expr,
    supplied: &'a Expr,
    expected: Option<&str>,
    infer: &impl Fn(&Expr) -> Option<String>,
) -> &'a Expr {
    if matches!(known, Expr::Cast { .. }) {
        return supplied;
    }
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = supplied
    else {
        return supplied;
    };
    let Some(cast_ty) = canonical_cast_type(data_type) else {
        return supplied;
    };
    if let Some(expected) = expected {
        if same_canonical_type(&cast_ty, &normalize_base_type(expected))
            && infer(known).is_some_and(|from| is_widening(&from, &cast_ty))
        {
            return unwrap_nested(expr);
        }
    }
    supplied
}

pub(super) fn infer_expr_type<'a>(
    expr: &Expr,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Option<String> {
    match unwrap_nested(expr) {
        Expr::Identifier(ident) => column_type(&ident_key(ident)).map(normalize_base_type),
        Expr::Cast {
            data_type,
            format: None,
            ..
        } => canonical_cast_type(data_type),
        Expr::UnaryOp { expr, .. } => infer_expr_type(expr, column_type),
        Expr::Value(value) => match &value.value {
            Value::Number(raw, _) => Some(if raw.contains(['.', 'e', 'E']) {
                "numeric".to_string()
            } else if raw.parse::<i32>().is_ok() {
                "integer".to_string()
            } else {
                "bigint".to_string()
            }),
            _ => None,
        },
        Expr::BinaryOp { left, op, right } => match op {
            BinaryOperator::Plus
            | BinaryOperator::Minus
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Modulo => max_numeric_type(
                infer_expr_type(left, column_type).as_deref(),
                infer_expr_type(right, column_type).as_deref(),
            )
            .map(str::to_string),
            BinaryOperator::StringConcat => {
                let infer = |expr: &Expr| infer_expr_type(expr, column_type);
                (is_scalar_string_expr(left, &infer) && is_scalar_string_expr(right, &infer))
                    .then(|| "text".to_string())
            }
            _ => None,
        },
        Expr::Function(func) => super::functions::infer_function_type(func, column_type),
        Expr::Trim { expr, .. } | Expr::Substring { expr, .. } => {
            let infer = |e: &Expr| infer_expr_type(e, column_type);
            is_scalar_string_expr(expr, &infer).then(|| "text".to_string())
        }
        _ => None,
    }
}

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

pub(super) fn is_non_text_string_type(ty: &str) -> bool {
    matches!(
        normalize_base_type(ty).as_str(),
        "character varying" | "varchar" | "character" | "bpchar" | "char"
    )
}

pub(super) fn is_scalar_string_type(ty: &str) -> bool {
    normalize_base_type(ty) == "text" || is_non_text_string_type(ty)
}

pub(super) fn is_scalar_string_expr(expr: &Expr, infer: &impl Fn(&Expr) -> Option<String>) -> bool {
    matches!(
        unwrap_nested(expr),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    ) || infer(expr).as_deref().is_some_and(is_scalar_string_type)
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

fn normalize_base_type(ty: &str) -> String {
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
