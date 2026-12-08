use super::types::{
    is_scalar_string_expr, is_string_literal, is_widening, max_numeric_type, normalize_base_type,
    same_canonical_type,
};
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

pub(super) fn strip_literal_cast<'a>(
    known: &Expr,
    supplied: &'a Expr,
    expected: Option<&str>,
) -> &'a Expr {
    if matches!(known, Expr::Cast { .. }) {
        return supplied;
    }
    let Some(expected) = expected else {
        return supplied;
    };
    let expected = normalize_base_type(expected);
    if let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = supplied
    {
        let allowed = canonical_cast_type(data_type).is_some_and(|base| {
            !matches!(base.as_str(), "char" | "character" | "bpchar")
                && same_canonical_type(&base, &expected)
        });
        if allowed && is_string_literal(expr) {
            return unwrap_nested(expr);
        }
    }
    supplied
}

pub(super) fn common_literal_type<'a>(
    exprs: &[&Expr],
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> Option<String> {
    let mut has_literal = false;
    let mut common: Option<String> = None;
    for expr in exprs {
        let inner = unwrap_nested(expr);
        if matches!(inner, Expr::Value(v) if matches!(v.value, Value::Null)) {
            continue;
        }
        if is_string_literal(inner) {
            has_literal = true;
            continue;
        }
        let ty = infer_expr_type(inner, cols)?;
        if let Some(existing) = &common {
            if !same_canonical_type(existing, &ty) {
                return None;
            }
        } else {
            common = Some(ty);
        }
    }
    common.or_else(|| has_literal.then(|| "text".to_string()))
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
