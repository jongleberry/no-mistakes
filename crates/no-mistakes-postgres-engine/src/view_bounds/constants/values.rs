use crate::view_bounds::scalar;
use no_mistakes_postgres_sql::erased_visit_mut::VisitMutErased;
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{
    Expr, GroupByExpr, Query, Select, SelectItem, SetExpr, TableAliasColumnDef, TableFactor,
    UnaryOperator, Values,
};
use std::collections::BTreeMap;

mod substitute;
use substitute::Substitute;

pub(super) fn values_rows(
    values: &Values,
    functions: &[String],
    aliases: &[TableAliasColumnDef],
) -> Option<Vec<(String, Vec<Expr>)>> {
    let width = values.rows.first()?.len();
    if width == 0
        || aliases.len() > width
        || values.rows.iter().any(|row| {
            row.len() != width || row.iter().any(|expr| !scalar::scalar(expr, functions))
        })
    {
        return None;
    }
    let mut columns = Vec::with_capacity(width);
    for col in 0..width {
        let name = aliases
            .get(col)
            .map_or_else(|| format!("column{}", col + 1), |a| ident_key(&a.name));
        let exprs = values.rows.iter().map(|row| row[col].clone()).collect();
        columns.push((name, exprs));
    }
    Some(columns)
}

pub(super) fn select_from_values(
    select: &Select,
    functions: &[String],
) -> Option<Vec<(String, Vec<Expr>)>> {
    if select.distinct.is_some()
        || select.selection.is_some()
        || select.having.is_some()
        || !select.named_window.is_empty()
        || !matches!(&select.group_by, GroupByExpr::Expressions(items, modifiers)
            if items.is_empty() && modifiers.is_empty())
        || select.from.len() != 1
        || !select.from[0].joins.is_empty()
    {
        return None;
    }
    let TableFactor::Derived {
        lateral: false,
        subquery,
        alias: Some(alias),
        sample: None,
    } = &select.from[0].relation
    else {
        return None;
    };
    if subquery.with.is_some()
        || subquery.limit_clause.is_some()
        || subquery.fetch.is_some()
        || subquery.order_by.is_some()
    {
        return None;
    }
    let SetExpr::Values(values) = &*subquery.body else {
        return None;
    };
    let row_count = values.rows.len();
    let derived_cols = values_rows(values, functions, &alias.columns)?;
    let mut lookup = BTreeMap::new();
    for (name, exprs) in derived_cols {
        if name.is_empty() || lookup.insert(name, exprs).is_some() {
            return None;
        }
    }
    let qualifier = ident_key(&alias.name);
    let mut result = Vec::with_capacity(select.projection.len());
    for item in &select.projection {
        let (expr, explicit_name) = match item {
            SelectItem::ExprWithAlias { expr, alias } => (expr, Some(ident_key(alias))),
            SelectItem::UnnamedExpr(expr) => (expr, None),
            _ => return None,
        };
        let name = explicit_name.unwrap_or_else(|| inferred_name(expr, &qualifier));
        let mut exprs = Vec::with_capacity(row_count);
        for row_idx in 0..row_count {
            let mut substituted = expr.clone();
            let mut sub = Substitute {
                qualifier: &qualifier,
                columns: &lookup,
                row_idx,
            };
            if substituted.visit_mut_erased(&mut sub).is_break()
                || !scalar::scalar(&substituted, functions)
            {
                return None;
            }
            exprs.push(substituted);
        }
        result.push((name, exprs));
    }
    Some(result)
}

#[derive(Clone)]
pub(super) enum ColumnValue {
    Single(Expr),
    Multi(Expr),
}

impl ColumnValue {
    #[cfg(test)]
    pub(super) fn expr(&self) -> &Expr {
        match self {
            Self::Single(expr) | Self::Multi(expr) => expr,
        }
    }
}

pub(super) fn representative(exprs: &[Expr], functions: &[String]) -> ColumnValue {
    if exprs.len() == 1 {
        return ColumnValue::Single(exprs[0].clone());
    }
    let chosen = exprs
        .iter()
        .find(|e| scalar::uses_configured_function(e, functions))
        .unwrap_or(&exprs[0])
        .clone();
    let all_same = exprs.iter().all(|e| e == &exprs[0]);
    let value = if all_same {
        chosen
    } else {
        // Differing multi-row values must never match a bare literal/range partial-index predicate.
        Expr::UnaryOp {
            op: UnaryOperator::Plus,
            expr: Box::new(chosen),
        }
    };
    ColumnValue::Multi(value)
}

fn inferred_name(expr: &Expr, qualifier: &str) -> String {
    match expr {
        Expr::Identifier(id) => ident_key(id),
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [q, col] if ident_key(q) == qualifier => ident_key(col),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

pub(super) fn query_columns(
    query: &Query,
    functions: &[String],
) -> Option<Vec<(String, Vec<Expr>)>> {
    if query.with.is_some() {
        return None;
    }
    match &*query.body {
        SetExpr::Values(values) => values_rows(values, functions, &[]),
        SetExpr::Select(select) if select.from.is_empty() => select
            .projection
            .iter()
            .map(|item| match item {
                SelectItem::ExprWithAlias { expr, alias } => {
                    Some((ident_key(alias), vec![expr.clone()]))
                }
                SelectItem::UnnamedExpr(expr) => Some((String::new(), vec![expr.clone()])),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .filter(|cols| {
                cols.iter()
                    .all(|(_, exprs)| exprs.iter().all(|e| scalar::scalar(e, functions)))
            }),
        SetExpr::Select(select) => select_from_values(select, functions),
        _ => None,
    }
}
