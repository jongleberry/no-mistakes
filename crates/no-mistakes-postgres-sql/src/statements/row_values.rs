//! The elements of a `(…)` or `ROW(…)` value, for every reader of `SET (…) = …`.

use crate::idents::unwrap_expr;
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName, ObjectNamePart,
};

/// `None` for any other value, and for a `ROW(…)` whose elements are not all
/// expressions, such as `ROW(t.*)`.
pub(super) fn row_items(value: &Expr) -> Option<Vec<&Expr>> {
    match unwrap_expr(value) {
        Expr::Tuple(items) => Some(items.iter().collect()),
        Expr::Function(function) if is_row(&function.name) => arguments(function),
        _ => None,
    }
}

fn is_row(name: &ObjectName) -> bool {
    matches!(name.0.as_slice(), [ObjectNamePart::Identifier(ident)]
        if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("row"))
}

fn arguments(function: &Function) -> Option<Vec<&Expr>> {
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    let plain = matches!(function.parameters, FunctionArguments::None)
        && function.filter.is_none()
        && function.over.is_none()
        && function.within_group.is_empty()
        && list.clauses.is_empty()
        && list.duplicate_treatment.is_none();
    let items = list.args.iter().map(|argument| match argument {
        FunctionArg::Unnamed(FunctionArgExpr::Expr(item)) => Some(item),
        _ => None,
    });
    items.collect::<Option<_>>().filter(|_| plain)
}

pub(super) fn all_pairs(
    targets: &[ObjectName],
    value: &Expr,
    mut match_pair: impl FnMut(&ObjectName, &Expr) -> bool,
) -> bool {
    !targets.is_empty()
        && row_items(value).is_some_and(|items| {
            targets.len() == items.len()
                && targets
                    .iter()
                    .zip(items)
                    .all(|(target, item)| match_pair(target, item))
        })
}
