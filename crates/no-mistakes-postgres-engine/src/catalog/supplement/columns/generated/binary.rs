use super::{
    casts::{
        canonical_cast_type, infer_expr_type, is_non_text_string_type, is_scalar_string_expr,
        is_varchar_type, max_numeric_type, strip_matching_cast, unwrap_nested,
    },
    eq_expr,
};
use sqlparser::ast::{BinaryOperator, CastKind, Expr};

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
