use sqlparser::ast::{
    Distinct, Expr, OrderByExpr, OrderByKind, Query, Select, SelectItem, SetExpr, SetOperator,
    SetQuantifier, Values,
};

mod ctes;
mod qualified;
mod shadow;
mod whole_row;
pub(crate) use ctes::cte_demands;
pub use ctes::narrowed_ctes;
pub use qualified::{classify_qualified_wildcard, QualifiedWildcardTarget};
pub use whole_row::WholeRowUses;

pub fn derived_output_columns(query: &Query) -> Option<Vec<String>> {
    overlay_derived_columns(query, &[])
}

pub fn overlay_derived_columns(query: &Query, alias_cols: &[String]) -> Option<Vec<String>> {
    let mut body = query.body.as_ref();
    while let SetExpr::Query(inner) = body {
        body = &inner.body;
    }
    if let SetExpr::Values(values) = body {
        return aliased_values_columns(values, alias_cols);
    }
    let SetExpr::Select(select) = body else {
        return None;
    };
    let mut cols = Vec::with_capacity(select.projection.len().max(alias_cols.len()));
    for (i, item) in select.projection.iter().enumerate() {
        if matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
        ) {
            return None;
        }
        if let Some(alias) = alias_cols.get(i) {
            cols.push(alias.clone());
        } else {
            match item {
                SelectItem::ExprWithAlias { alias, .. } => {
                    cols.push(crate::idents::ident_key(alias));
                }
                SelectItem::UnnamedExpr(Expr::Identifier(id)) => {
                    cols.push(crate::idents::ident_key(id));
                }
                SelectItem::UnnamedExpr(Expr::CompoundIdentifier(parts)) => {
                    cols.push(crate::idents::ident_key(parts.last()?));
                }
                SelectItem::UnnamedExpr(Expr::Value(_)) => {
                    cols.push("?column?".to_string());
                }
                _ => return None,
            }
        }
    }
    Some(cols)
}

fn aliased_values_columns(values: &Values, alias_cols: &[String]) -> Option<Vec<String>> {
    let width = values.rows.first()?.content.len();
    if width == 0
        || values.rows.iter().any(|row| row.content.len() != width)
        || alias_cols.len() < width
    {
        return None;
    }
    Some(alias_cols[..width].to_vec())
}

pub fn query_order(query: &Query) -> &[OrderByExpr] {
    match query.order_by.as_ref().map(|order| &order.kind) {
        Some(OrderByKind::Expressions(exprs)) => exprs,
        _ => &[],
    }
}

pub fn narrows_projection(select: &Select, narrowed: bool) -> bool {
    narrowed && !matches!(select.distinct, Some(Distinct::Distinct))
}

pub fn visible_items(select: &Select, narrowed: bool) -> impl Iterator<Item = &SelectItem> {
    let narrowed = narrows_projection(select, narrowed);
    select.projection.iter().filter(move |item| {
        !narrowed
            || !match item {
                SelectItem::Wildcard(_) => true,
                SelectItem::QualifiedWildcard(kind, _) => matches!(
                    classify_qualified_wildcard(kind),
                    QualifiedWildcardTarget::ObjectName(_)
                        | QualifiedWildcardTarget::ParenthesizedIdent(_)
                ),
                _ => false,
            }
    })
}

pub fn keeps_narrowing(op: &SetOperator, quantifier: &SetQuantifier) -> bool {
    matches!(
        (op, quantifier),
        (
            SetOperator::Union,
            SetQuantifier::All | SetQuantifier::AllByName
        )
    )
}
