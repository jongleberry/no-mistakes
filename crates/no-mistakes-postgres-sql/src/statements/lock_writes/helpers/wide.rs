use super::super::{unwrap_expr, Expr, PlaceholderPositions};
use super::{column, generated};
use crate::idents::{ident_key, relation_part_key};

pub(super) fn bare_name(name: &sqlparser::ast::ObjectName) -> Option<String> {
    match name.0.as_slice() {
        [_, .., last] => last.as_ident().map(ident_key),
        _ => None,
    }
}
pub(super) fn wide_column(
    expr: &Expr,
    qualifier: Option<&str>,
    positions: PlaceholderPositions<'_>,
) -> Option<String> {
    let Expr::CompoundIdentifier(ids) = unwrap_expr(expr) else {
        return column(expr, qualifier, positions);
    };
    let prefix = &ids[..ids.len().saturating_sub(1)];
    let join = |key: fn(&str) -> String| {
        prefix
            .iter()
            .map(|id| key(&ident_key(id)))
            .collect::<Vec<_>>()
            .join(".")
    };
    (ids.len() >= 2
        && !ids.iter().any(|id| generated(id, positions))
        && qualifier.is_some_and(|q| join(str::to_string) == q || join(relation_part_key) == q))
    .then(|| ids.last().map(ident_key))
    .flatten()
}
