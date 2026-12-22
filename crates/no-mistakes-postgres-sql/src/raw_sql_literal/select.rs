use super::StatementSlice;
use sqlparser::ast::{Expr, Query, Select, SelectItem, SetExpr};

pub(super) fn is_valid_postgres_query(query: &Query, slice: &StatementSlice<'_>) -> bool {
    if slice.starts_with_table_keyword() {
        return slice.bare_two_word_has_sql_signal();
    }
    match query.body.as_ref() {
        SetExpr::Select(select) => !is_fromless_identifier_select(query, select),
        _ => true,
    }
}

fn is_fromless_identifier_select(query: &Query, select: &Select) -> bool {
    if query.with.is_some()
        || query.order_by.is_some()
        || query.limit_clause.is_some()
        || query.fetch.is_some()
        || !query.locks.is_empty()
        || !select.from.is_empty()
        || select.selection.is_some()
        || select.having.is_some()
        || select.qualify.is_some()
        || !select.lateral_views.is_empty()
        || !select.cluster_by.is_empty()
        || !select.distribute_by.is_empty()
        || !select.sort_by.is_empty()
        || !select.named_window.is_empty()
        || select.into.is_some()
    {
        return false;
    }
    !select.projection.is_empty()
        && select.projection.iter().all(|item| match item {
            SelectItem::UnnamedExpr(expr)
            | SelectItem::ExprWithAlias { expr, .. }
            | SelectItem::ExprWithAliases { expr, .. } => {
                matches!(expr, Expr::Identifier(_) | Expr::CompoundIdentifier(_))
            }
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _) => true,
        })
}
