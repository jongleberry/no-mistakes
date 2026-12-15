use sqlparser::ast::{Query, SelectItem, SetExpr};

pub(crate) fn query_value_width(query: &Query) -> Option<usize> {
    set_expr_width(&query.body)
}

fn set_expr_width(expr: &SetExpr) -> Option<usize> {
    match expr {
        SetExpr::Values(values) => values.rows.iter().map(|row| row.len()).max(),
        SetExpr::Select(select) => select_width(&select.projection),
        SetExpr::Query(query) => query_value_width(query),
        SetExpr::SetOperation { left, right, .. } => {
            match (set_expr_width(left), set_expr_width(right)) {
                (Some(left), Some(right)) => Some(left.max(right)),
                (left, right) => left.or(right),
            }
        }
        _ => None,
    }
}

fn select_width(projection: &[SelectItem]) -> Option<usize> {
    if projection.iter().any(|item| {
        matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _)
        )
    }) {
        return Some(usize::MAX);
    }
    Some(projection.len())
}

pub(crate) fn insert_defaults(insert: &sqlparser::ast::Insert) -> Vec<bool> {
    if insert.columns.is_empty() {
        if let Some(SetExpr::Values(values)) = insert.source.as_ref().map(|q| q.body.as_ref()) {
            return defaults(values);
        }
    }
    Vec::new()
}

pub(crate) fn merge_defaults(insert: &sqlparser::ast::MergeInsertExpr) -> Vec<bool> {
    match &insert.kind {
        sqlparser::ast::MergeInsertKind::Values(values) if insert.columns.is_empty() => {
            defaults(values)
        }
        _ => Vec::new(),
    }
}

fn defaults(values: &sqlparser::ast::Values) -> Vec<bool> {
    (0..values.rows.first().map_or(0, |row| row.len()))
        .map(|index| {
            values.rows.iter().all(|row| {
                matches!(row.get(index), Some(sqlparser::ast::Expr::Identifier(id))
                if id.quote_style.is_none() && id.value.eq_ignore_ascii_case("default"))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
