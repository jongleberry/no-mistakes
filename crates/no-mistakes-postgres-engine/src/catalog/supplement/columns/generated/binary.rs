use super::{
    casts::{
        infer_expr_type, is_varchar_type, max_numeric_type, strip_matching_cast, unwrap_nested,
    },
    eq_expr,
};
use sqlparser::ast::{BinaryOperator, Expr};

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
            let l_ok = infer(l1).is_some_and(|t| is_varchar_type(&t));
            let r_ok = infer(r1).is_some_and(|t| is_varchar_type(&t));
            let l2s = if l_ok {
                strip_matching_cast(unwrap_nested(l1), unwrap_nested(l2), Some("text"), &infer)
            } else {
                l2
            };
            let r2s = if r_ok {
                strip_matching_cast(unwrap_nested(r1), unwrap_nested(r2), Some("text"), &infer)
            } else {
                r2
            };
            return eq_expr(l1, l2s, cols) && eq_expr(r1, r2s, cols);
        }
        _ => None,
    };
    let l2 = strip_matching_cast(unwrap_nested(l1), unwrap_nested(l2), promoted, &infer);
    let r2 = strip_matching_cast(unwrap_nested(r1), unwrap_nested(r2), promoted, &infer);
    eq_expr(l1, l2, cols) && eq_expr(r1, r2, cols)
}
