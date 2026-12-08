use super::columns::{classify_column, CollectedCol, RelationRef};
use crate::idents::visit_child_exprs;
use sqlparser::ast::Expr;

/// Collect every column of `rel` referenced inside a range operand that is not a plain
/// column (a function call, arithmetic, `CASE`), so the caller can abstain.
pub(super) fn collect_opaque_columns(
    expr: &Expr,
    rel: &RelationRef,
    allow_bare: bool,
    recovered_placeholder_positions: &[(u32, u32)],
    columns: &mut Vec<String>,
) {
    if let Some(
        CollectedCol::Qualified(column)
        | CollectedCol::Unqualified(column)
        | CollectedCol::SchemaQualified(_, column),
    ) = classify_column(expr, rel, allow_bare, recovered_placeholder_positions)
    {
        columns.push(column);
        return;
    }
    visit_child_exprs(expr, &mut |child| {
        collect_opaque_columns(
            child,
            rel,
            allow_bare,
            recovered_placeholder_positions,
            columns,
        );
    });
}
