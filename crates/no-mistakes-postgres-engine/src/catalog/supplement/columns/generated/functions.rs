use super::{
    casts::{
        common_literal_type, infer_expr_type, strip_literal_cast, strip_matching_cast,
        unwrap_nested,
    },
    eq_expr, eq_typed_expr,
    types::is_scalar_string_expr,
};
use crate::catalog::normalize_expression;
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentList, FunctionArguments, Value,
};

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

fn builtin_text_function(func: &Function, args: &FunctionArgumentList) -> Option<String> {
    if func.filter.is_some()
        || func.over.is_some()
        || !func.within_group.is_empty()
        || args.duplicate_treatment.is_some()
        || !args.clauses.is_empty()
    {
        return None;
    }
    let (true, name) = builtin_fn_name(func)? else {
        return None;
    };
    Some(name)
}

fn is_builtin_text_arg(name: &str, len: usize, index: usize) -> bool {
    match name {
        "length" | "char_length" | "character_length" | "octet_length" | "bit_length" | "lower"
        | "upper" | "initcap" | "reverse" | "md5" => len == 1 && index == 0,
        "btrim" | "ltrim" | "rtrim" => (1..=2).contains(&len),
        "left" | "right" | "repeat" => len == 2 && index == 0,
        "substr" | "substring" => (2..=3).contains(&len) && index == 0,
        "lpad" | "rpad" => (2..=3).contains(&len) && (index == 0 || index == 2),
        "strpos" => len == 2 && index < 2,
        "replace" | "translate" => len == 3 && index < 3,
        "split_part" => len == 3 && index < 2,
        "regexp_replace" => (3..=6).contains(&len) && index < 3,
        _ => false,
    }
}

pub(super) fn eq_function<'a>(
    f1: &Function,
    f2: &Function,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    if normalize_expression(&f1.name.to_string()) != normalize_expression(&f2.name.to_string())
        || f1.filter != f2.filter
        || f1.null_treatment != f2.null_treatment
        || f1.over != f2.over
        || f1.within_group != f2.within_group
    {
        return false;
    }
    let (FunctionArguments::List(a1), FunctionArguments::List(a2)) = (&f1.args, &f2.args) else {
        return normalize_expression(&f1.to_string()) == normalize_expression(&f2.to_string());
    };
    if a1.duplicate_treatment != a2.duplicate_treatment
        || a1.clauses != a2.clauses
        || a1.args.len() != a2.args.len()
    {
        return false;
    }
    let builtin_name = builtin_text_function(f1, a1);
    let common_ty = matches!(
        builtin_fn_name(f1),
        Some((_, ref name)) if matches!(name.as_str(), "coalesce" | "nullif")
    )
    .then(|| {
        a1.args
            .iter()
            .map(|arg| match arg {
                FunctionArg::Unnamed(FunctionArgExpr::Expr(e)) => Some(e),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
    })
    .flatten()
    .and_then(|exprs| common_literal_type(&exprs, cols));
    let len = a1.args.len();
    a1.args
        .iter()
        .zip(&a2.args)
        .enumerate()
        .all(|(idx, (x, y))| match (x, y) {
            (
                FunctionArg::Unnamed(FunctionArgExpr::Expr(e1)),
                FunctionArg::Unnamed(FunctionArgExpr::Expr(e2)),
            ) => {
                if builtin_name
                    .as_deref()
                    .is_some_and(|name| is_builtin_text_arg(name, len, idx))
                {
                    let e2 = strip_matching_cast(
                        unwrap_nested(e1),
                        unwrap_nested(e2),
                        Some("text"),
                        &|e| infer_expr_type(e, cols),
                    );
                    let e2 = strip_literal_cast(unwrap_nested(e1), e2, Some("text"));
                    eq_expr(e1, e2, cols)
                } else if let Some(expected) = common_ty.as_deref() {
                    eq_typed_expr(e1, e2, Some(expected), cols)
                } else {
                    eq_expr(e1, e2, cols)
                }
            }
            _ => normalize_expression(&x.to_string()) == normalize_expression(&y.to_string()),
        })
}
