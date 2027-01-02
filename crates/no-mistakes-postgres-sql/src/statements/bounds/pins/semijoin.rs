use super::super::functions::unnest_kind_at;
use crate::idents::{ident_key, unwrap_expr};
use crate::statements::{value::PlaceholderPositions, SqlBoundItemKind};
use sqlparser::ast::{BinaryOperator, Expr, GroupByExpr, Query, SelectItem, SetExpr, TableFactor};

/// A caller array supplies a set of candidate values, just like ANY. The catalog
/// still has to prove that the outer column completes a unique key.
pub(super) fn outer_column<'a>(
    query: &'a Query,
    positions: PlaceholderPositions<'_>,
) -> Option<&'a Expr> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    // Aggregation can emit a row even when the equality matched nothing.
    if !matches!(
        select.projection.as_slice(),
        [SelectItem::UnnamedExpr(Expr::Value(_))]
    ) || select.having.is_some()
        || select.distinct.is_some()
        || query.order_by.is_some()
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
    {
        return None;
    }
    let [from] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::UNNEST {
        alias: Some(alias),
        array_exprs,
        ..
    } = &from.relation
    else {
        return None;
    };
    let [column] = alias.columns.as_slice() else {
        return None;
    };
    if !from.joins.is_empty()
        || array_exprs.len() != 1
        || !matches!(
            unnest_kind_at(array_exprs, positions),
            SqlBoundItemKind::Other
        )
    {
        return None;
    }
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::Eq,
        right,
    } = unwrap_expr(select.selection.as_ref()?)
    else {
        return None;
    };
    // Require distinct qualifiers. A bare name can bind inside the subquery,
    // and a local alias can shadow the outer table.
    let local = ident_key(&alias.name);
    for (input, outer) in [(left, right), (right, left)] {
        let (Expr::CompoundIdentifier(inner), Expr::CompoundIdentifier(key)) =
            (unwrap_expr(input), unwrap_expr(outer))
        else {
            return None;
        };
        let ([owner, field], [table, _]) = (inner.as_slice(), key.as_slice()) else {
            return None;
        };
        if ident_key(owner) == local
            && ident_key(field) == ident_key(&column.name)
            && ident_key(table) != local
        {
            return Some(outer);
        }
    }
    None
}
