use sqlparser::ast::{
    Distinct, OrderByExpr, OrderByKind, Query, Select, SelectItem, SetOperator, SetQuantifier,
};

mod ctes;
mod qualified;
mod shadow;
mod whole_row;
pub use ctes::narrowed_ctes;
pub use qualified::{classify_qualified_wildcard, QualifiedWildcardTarget};
pub use whole_row::WholeRowUses;

pub fn query_order(query: &Query) -> &[OrderByExpr] {
    match query.order_by.as_ref().map(|order| &order.kind) {
        Some(OrderByKind::Expressions(exprs)) => exprs,
        _ => &[],
    }
}

pub fn visible_items(select: &Select, narrowed: bool) -> impl Iterator<Item = &SelectItem> {
    let narrowed = narrowed && !matches!(select.distinct, Some(Distinct::Distinct));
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
