use super::{hits, Cols, Ctx};
use crate::idents::{ident_key, unwrap_expr};
use crate::SqlNullColumn;
use sqlparser::ast::{Expr, Value};
use std::collections::BTreeMap;

pub(super) fn test(expr: &Expr, ctx: &Ctx<'_, impl super::super::Projection>) -> Cols {
    let mut cols = Cols::default();
    cols.null_columns.extend(column(expr, ctx));
    cols
}

fn column(
    expr: &Expr,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> Option<(SqlNullColumn, bool)> {
    let scoped = |name, join_peers| SqlNullColumn {
        name,
        before_join_alias: !ctx.top_selection
            && !ctx.join_has_column_aliases
            && ctx.instances[ctx.index].outer_join_column_aliases.is_some(),
        qualified_relation: None,
        join_peers,
    };
    if let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) {
        if let [schema, table, name] = parts.as_slice() {
            // A short qualifier is ambiguous when schemas share a table name.
            let source = &ctx.instances[ctx.index];
            if source.alias.is_some() || ctx.alias_hidden {
                return None;
            }
            let table = ident_key(table);
            let qualified = format!("{}.{}", ident_key(schema), table);
            let mut test = scoped(ident_key(name), None);
            if source.table == table {
                test.qualified_relation = Some(qualified);
                return Some((test, false));
            }
            return (source.table == qualified).then_some((test, true));
        }
    }
    let mut hit = hits::column_hit(expr, ctx)?;
    // A non-FULL USING join exposes one merged key. Other FROM items
    // still compete for a bare name, even when the join itself is unique.
    if ctx.top_selection && matches!(unwrap_expr(expr), Expr::Identifier(_)) {
        if let Some(merged) = ctx.instances[ctx.index].using_merged_peers.get(&hit.column) {
            hit.join_peers = Some(
                (0..ctx.instances.len())
                    .filter(|i| !merged.contains(i))
                    .collect(),
            );
        }
    }
    hit.all_base
        .then(|| (scoped(hit.column, hit.join_peers), hit.proven))
}

pub(super) fn literal(value: &Value) -> Cols {
    Cols {
        never_true: matches!(value, Value::Boolean(false) | Value::Null),
        ..Cols::default()
    }
}

type NullTests = BTreeMap<SqlNullColumn, bool>;

// Each occurrence has at most one visible join qualifier within a predicate.
// If one arm uses the bare name, ownership must hold across the full FROM.
pub(super) fn both(left: NullTests, right: NullTests) -> NullTests {
    let mut common = NullTests::new();
    for (test, proven) in &left {
        if let Some(other) = right.get(test) {
            common.insert(test.clone(), *proven && *other);
        }
    }
    for (qualified, bare) in [(&left, &right), (&right, &left)] {
        for test in qualified.keys().filter(|test| test.join_peers.is_some()) {
            let mut unqualified = test.clone();
            unqualified.join_peers = None;
            if bare.contains_key(&unqualified) {
                common.entry(unqualified).or_insert(false);
            }
        }
    }
    common
}

// A positive EXISTS needs a matching row. Restrict this proof to literal
// projections without grouping, since aggregates can emit a row on empty input.
pub(super) fn exists(
    query: &sqlparser::ast::Query,
    ctx: &Ctx<'_, impl super::super::Projection>,
) -> Cols {
    use sqlparser::ast::{GroupByExpr, SelectItem, SetExpr, TableFactor};
    let SetExpr::Select(select) = query.body.as_ref() else {
        return Cols::default();
    };
    let ([source], Some(predicate), Some(outer)) = (
        select.from.as_slice(),
        &select.selection,
        &ctx.instances[ctx.index].alias,
    ) else {
        return Cols::default();
    };
    let TableFactor::Table {
        alias: Some(local),
        args: None,
        ..
    } = &source.relation
    else {
        return Cols::default();
    };
    if crate::idents::stored_identifier(&ident_key(&local.name))
        == crate::idents::stored_identifier(outer)
        || !source.joins.is_empty()
        || !matches!(
            select.projection.as_slice(),
            [SelectItem::UnnamedExpr(Expr::Value(_))]
        )
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, _) if keys.is_empty())
        || select.having.is_some()
        || !select.named_window.is_empty()
        || query.order_by.is_some()
        || select.distinct.is_some()
    {
        return Cols::default();
    }
    correlated(predicate, outer, ctx)
}

fn correlated(expr: &Expr, outer: &str, ctx: &Ctx<'_, impl super::super::Projection>) -> Cols {
    use sqlparser::ast::BinaryOperator;
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => super::sets::union(correlated(left, outer, ctx), correlated(right, outer, ctx)),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Or,
            right,
        } => super::sets::intersect(correlated(left, outer, ctx), correlated(right, outer, ctx)),
        Expr::IsNull(value)
            if matches!(unwrap_expr(value), Expr::CompoundIdentifier(parts)
            if matches!(parts.as_slice(), [alias, _] if ident_key(alias) == outer)) =>
        {
            test(value, ctx)
        }
        _ => Cols::default(),
    }
}
