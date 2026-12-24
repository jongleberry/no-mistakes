use crate::idents::unwrap_expr;
use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName};

/// The elements of a `(…)` or `ROW(…)` value. An element that is not one expression,
/// such as `t.*`, is `None`. A value that is not a row constructor has no elements.
pub(super) fn elements(value: &Expr) -> Option<Vec<Option<&Expr>>> {
    match unwrap_expr(value) {
        Expr::Tuple(values) => Some(values.iter().map(Some).collect()),
        Expr::Function(function)
            if matches!(function.name.0.as_slice(), [part] if part.as_ident()
                .is_some_and(|name| name.quote_style.is_none() && name.value.eq_ignore_ascii_case("row"))) =>
        {
            let FunctionArguments::List(list) = &function.args else {
                return None;
            };
            let plain = matches!(function.parameters, FunctionArguments::None)
                && function.filter.is_none()
                && function.over.is_none()
                && function.within_group.is_empty()
                && list.clauses.is_empty()
                && list.duplicate_treatment.is_none();
            plain.then(|| {
                list.args
                    .iter()
                    .map(|argument| match argument {
                        FunctionArg::Unnamed(FunctionArgExpr::Expr(value)) => Some(value),
                        _ => None,
                    })
                    .collect()
            })
        }
        _ => None,
    }
}

pub(super) fn all_pairs(
    targets: &[ObjectName],
    value: &Expr,
    mut match_pair: impl FnMut(&ObjectName, &Expr) -> bool,
) -> bool {
    let Some(values) = elements(value) else {
        return false;
    };
    !targets.is_empty()
        && targets.len() == values.len()
        && targets
            .iter()
            .zip(values)
            .all(|(target, value)| value.is_some_and(|value| match_pair(target, value)))
}
