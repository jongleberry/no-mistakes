use super::super::select::StarScope;
use super::SqlSelectFact;
use sqlparser::ast::{SelectItem, SelectItemQualifiedWildcardKind};

pub(super) fn walk_returning(
    sql: &str,
    returning: Option<&[SelectItem]>,
    ctes: &[String],
    outer_scopes: &[StarScope],
    positions: super::super::value::PlaceholderPositions<'_>,
    selects: &mut Vec<SqlSelectFact>,
) {
    for item in returning.into_iter().flatten() {
        match item {
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. }
            | SelectItem::QualifiedWildcard(SelectItemQualifiedWildcardKind::Expr(expr), _) => {
                super::super::select::walk_expr_with_outer(
                    sql,
                    expr,
                    ctes,
                    false,
                    outer_scopes,
                    positions,
                    selects,
                );
            }
            _ => {}
        }
    }
}
