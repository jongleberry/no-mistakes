use super::{
    casts::{
        canonical_cast_type, infer_expr_type, is_non_text_string_type, is_scalar_string_expr,
        is_varchar_type, max_numeric_type, strip_matching_cast, unwrap_nested,
    },
    eq_expr,
};
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{
    BinaryOperator, CastKind, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments,
    Value,
};

pub(super) fn eq_binary<'a>(
    op: &BinaryOperator,
    l1: &Expr,
    r1: &Expr,
    l2: &Expr,
    r2: &Expr,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    let infer = |expr: &Expr| infer_expr_type(expr, cols);
    let promoted = match op {
        BinaryOperator::Plus
        | BinaryOperator::Minus
        | BinaryOperator::Multiply
        | BinaryOperator::Divide
        | BinaryOperator::Modulo => max_numeric_type(infer(l1).as_deref(), infer(r1).as_deref()),
        BinaryOperator::Eq
        | BinaryOperator::NotEq
        | BinaryOperator::Lt
        | BinaryOperator::LtEq
        | BinaryOperator::Gt
        | BinaryOperator::GtEq => {
            let l_ty = infer(l1);
            let r_ty = infer(r1);
            max_numeric_type(l_ty.as_deref(), r_ty.as_deref()).or_else(|| {
                (l_ty.as_deref().is_some_and(is_varchar_type)
                    || r_ty.as_deref().is_some_and(is_varchar_type))
                .then_some("text")
            })
        }
        BinaryOperator::StringConcat => {
            let scalar_concat =
                is_scalar_string_expr(l1, &infer) && is_scalar_string_expr(r1, &infer);
            let (l2s, r2s) = if scalar_concat {
                (
                    strip_concat_text_cast(unwrap_nested(l1), unwrap_nested(l2), &infer),
                    strip_concat_text_cast(unwrap_nested(r1), unwrap_nested(r2), &infer),
                )
            } else {
                (l2, r2)
            };
            return eq_expr(l1, l2s, cols) && eq_expr(r1, r2s, cols);
        }
        _ => None,
    };
    let l2 = strip_matching_cast(unwrap_nested(l1), unwrap_nested(l2), promoted, &infer);
    let r2 = strip_matching_cast(unwrap_nested(r1), unwrap_nested(r2), promoted, &infer);
    eq_expr(l1, l2, cols) && eq_expr(r1, r2, cols)
}

fn strip_concat_text_cast<'a>(
    known: &Expr,
    supplied: &'a Expr,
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
    if canonical_cast_type(data_type).as_deref() == Some("text")
        && infer(known).is_some_and(|from| is_non_text_string_type(&from))
    {
        return unwrap_nested(expr);
    }
    supplied
}

pub(super) fn infer_function_type<'a>(
    func: &Function,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> Option<String> {
    if func.filter.is_some() || func.over.is_some() || !func.within_group.is_empty() {
        return None;
    }
    let (qualified, name) = builtin_fn_name(func)?;
    let FunctionArguments::List(list) = &func.args else {
        return None;
    };
    if list.duplicate_treatment.is_some() || !list.clauses.is_empty() {
        return None;
    }
    let exprs: Vec<&Expr> = list
        .args
        .iter()
        .map(|arg| match arg {
            FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) => Some(expr),
            _ => None,
        })
        .collect::<Option<_>>()?;
    if exprs.is_empty() {
        return None;
    }
    let infer = |expr: &Expr| infer_expr_type(expr, column_type);
    match name.as_str() {
        "coalesce" | "nullif" => {
            let has_str = exprs.iter().any(|e| is_scalar_string_expr(e, &infer));
            let all_ok = exprs.iter().all(|e| {
                matches!(unwrap_nested(e), Expr::Value(v) if matches!(v.value, Value::Null))
                    || is_scalar_string_expr(e, &infer)
            });
            (has_str && all_ok).then(|| "text".to_string())
        }
        "concat" | "concat_ws" if qualified => Some("text".to_string()),
        "lower" | "upper" | "initcap" | "btrim" | "ltrim" | "rtrim" | "trim" | "substring"
        | "substr" | "left" | "right" | "replace" | "regexp_replace" | "reverse" | "split_part"
        | "lpad" | "rpad" | "repeat"
            if qualified =>
        {
            is_scalar_string_expr(exprs[0], &infer).then(|| "text".to_string())
        }
        _ => None,
    }
}

fn builtin_fn_name(func: &Function) -> Option<(bool, String)> {
    match func.name.0.as_slice() {
        [part] => part.as_ident().map(|ident| (false, ident_key(ident))),
        [schema, part]
            if schema
                .as_ident()
                .is_some_and(|ident| ident_key(ident) == "pg_catalog") =>
        {
            part.as_ident().map(|ident| (true, ident_key(ident)))
        }
        _ => None,
    }
}
