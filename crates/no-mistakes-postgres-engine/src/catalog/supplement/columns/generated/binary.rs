use super::{
    casts::{
        canonical_cast_type, common_literal_type, infer_expr_type, strip_matching_cast,
        unwrap_nested,
    },
    eq_expr, eq_typed_expr,
    types::{
        is_non_text_string_type, is_scalar_string_expr, is_string_literal, is_varchar_type,
        max_numeric_type,
    },
};
use sqlparser::ast::{BinaryOperator, CaseWhen, CastKind, Expr};

pub(super) fn eq_binary<'a>(
    op: &BinaryOperator,
    l1: &Expr,
    r1: &Expr,
    l2: &Expr,
    r2: &Expr,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    let infer = |expr: &Expr| infer_expr_type(expr, cols);
    let (promoted, l_expected, r_expected): (Option<&'static str>, Option<String>, Option<String>) =
        match op {
            BinaryOperator::Plus
            | BinaryOperator::Minus
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Modulo => {
                let p = max_numeric_type(infer(l1).as_deref(), infer(r1).as_deref());
                (p, p.map(str::to_string), p.map(str::to_string))
            }
            BinaryOperator::Eq
            | BinaryOperator::NotEq
            | BinaryOperator::Lt
            | BinaryOperator::LtEq
            | BinaryOperator::Gt
            | BinaryOperator::GtEq => {
                let l_ty = infer(l1);
                let r_ty = infer(r1);
                let p = max_numeric_type(l_ty.as_deref(), r_ty.as_deref()).or_else(|| {
                    (l_ty.as_deref().is_some_and(is_varchar_type)
                        || r_ty.as_deref().is_some_and(is_varchar_type))
                    .then_some("text")
                });
                let (le, re) = if let Some(ty) = p {
                    (Some(ty.to_string()), Some(ty.to_string()))
                } else if l_ty.is_some() || r_ty.is_some() {
                    (r_ty, l_ty)
                } else if is_string_literal(l1) && is_string_literal(r1) {
                    (Some("text".to_string()), Some("text".to_string()))
                } else {
                    (None, None)
                };
                (p, le, re)
            }
            BinaryOperator::StringConcat => {
                let scalar_concat =
                    is_scalar_string_expr(l1, &infer) && is_scalar_string_expr(r1, &infer);
                return if scalar_concat {
                    let l2s = strip_concat_text_cast(unwrap_nested(l1), unwrap_nested(l2), &infer);
                    let r2s = strip_concat_text_cast(unwrap_nested(r1), unwrap_nested(r2), &infer);
                    eq_typed_expr(l1, l2s, Some("text"), cols)
                        && eq_typed_expr(r1, r2s, Some("text"), cols)
                } else {
                    eq_expr(l1, l2, cols) && eq_expr(r1, r2, cols)
                };
            }
            _ => (None, None, None),
        };
    let l2 = strip_matching_cast(unwrap_nested(l1), unwrap_nested(l2), promoted, &infer);
    let r2 = strip_matching_cast(unwrap_nested(r1), unwrap_nested(r2), promoted, &infer);
    eq_typed_expr(l1, l2, l_expected.as_deref(), cols)
        && eq_typed_expr(r1, r2, r_expected.as_deref(), cols)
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

fn eq_opt<'a>(
    k: Option<&Expr>,
    s: Option<&Expr>,
    expected: Option<&str>,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    match (k, s) {
        (None, None) => true,
        (Some(k), Some(s)) => eq_typed_expr(k, s, expected, cols),
        _ => false,
    }
}

pub(super) fn eq_case<'a>(
    o1: Option<&Expr>,
    c1: &[CaseWhen],
    e1: Option<&Expr>,
    o2: Option<&Expr>,
    c2: &[CaseWhen],
    e2: Option<&Expr>,
    cols: &impl Fn(&str) -> Option<&'a str>,
) -> bool {
    if c1.len() != c2.len() {
        return false;
    }
    let cond_ty = match (o1, o2) {
        (None, None) => None,
        (Some(o1), Some(o2)) => {
            let cond_ty = infer_expr_type(o1, cols)
                .map(|ty| {
                    if is_varchar_type(&ty) {
                        "text".to_string()
                    } else {
                        ty
                    }
                })
                .or_else(|| {
                    (is_string_literal(o1) && c1.iter().all(|w| is_string_literal(&w.condition)))
                        .then(|| "text".to_string())
                });
            let o2 = strip_matching_cast(
                unwrap_nested(o1),
                unwrap_nested(o2),
                cond_ty.as_deref(),
                &|e| infer_expr_type(e, cols),
            );
            if !eq_typed_expr(o1, o2, cond_ty.as_deref(), cols) {
                return false;
            }
            cond_ty
        }
        _ => return false,
    };
    let res_exprs: Vec<&Expr> = c1.iter().map(|w| &w.result).chain(e1).collect();
    let res_ty = common_literal_type(&res_exprs, cols);
    c1.iter().zip(c2).all(|(a, b)| {
        eq_typed_expr(&a.condition, &b.condition, cond_ty.as_deref(), cols)
            && eq_typed_expr(&a.result, &b.result, res_ty.as_deref(), cols)
    }) && eq_opt(e1, e2, res_ty.as_deref(), cols)
}
