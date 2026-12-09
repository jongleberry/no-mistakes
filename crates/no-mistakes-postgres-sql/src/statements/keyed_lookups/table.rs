mod derived;

use crate::idents::{ident_key, relation_part_key, unwrap_expr};
use crate::output_label::implicit_label_in_from;
pub(in crate::statements) use derived::derived_columns;
pub(super) use derived::query_columns;
use sqlparser::ast::{
    Expr, Ident, ObjectName, Query, SelectItem, SetExpr, TableAlias, TableFactor, TableInheritance,
    TableWithJoins,
};

pub(super) fn output_label(item: &SelectItem, from: &[TableWithJoins]) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { expr, alias }
            if !matches!(
                unwrap_expr(expr),
                Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
            ) =>
        {
            Some(ident_key(alias))
        }
        SelectItem::UnnamedExpr(expr) => implicit_label_in_from(expr, from),
        _ => None,
    }
}

pub(super) fn column_reference(parts: &[Ident]) -> Option<(&Ident, String)> {
    let (column, qualifiers) = parts.split_last()?;
    let qualifiers = &qualifiers[usize::from(qualifiers.len() == 3)..];
    (!qualifiers.is_empty()).then(|| {
        let qualifier = qualifiers
            .iter()
            .map(|part| relation_part_key(&ident_key(part)))
            .collect::<Vec<_>>()
            .join(".");
        (column, qualifier)
    })
}

pub(super) fn lookup_table(factor: &TableFactor) -> Option<(&ObjectName, Option<&TableAlias>)> {
    match factor {
        TableFactor::Table {
            name,
            alias,
            args: None,
            sample: None,
            inheritance: None | Some(TableInheritance::IncludeDescendants),
            ..
        } if alias.as_ref().is_none_or(|alias| alias.columns.is_empty()) => {
            Some((name, alias.as_ref()))
        }
        _ => None,
    }
}

pub(in crate::statements) fn factor_alias(factor: &TableFactor) -> Option<&TableAlias> {
    match factor {
        TableFactor::Table { alias, .. }
        | TableFactor::Derived { alias, .. }
        | TableFactor::Function { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::UNNEST { alias, .. }
        | TableFactor::NestedJoin { alias, .. }
        | TableFactor::XmlTable { alias, .. }
        | TableFactor::JsonTable { alias, .. } => alias.as_ref(),
        _ => None,
    }
}

pub(super) fn derived_values_shape(factor: &TableFactor) -> Option<(usize, Option<&TableAlias>)> {
    let (subquery, alias) = derived_query(factor)?;
    let mut body = subquery.body.as_ref();
    while let SetExpr::Query(query) = body {
        body = query.body.as_ref();
    }
    values_shape(body, alias)
}

pub(super) fn query_values_shape<'a>(
    query: &Query,
    alias: Option<&'a TableAlias>,
) -> Option<(usize, Option<&'a TableAlias>)> {
    values_shape(crate::output_label::leftmost_output(&query.body), alias)
}

pub(super) fn derived_query(factor: &TableFactor) -> Option<(&Query, Option<&TableAlias>)> {
    let TableFactor::Derived {
        subquery, alias, ..
    } = factor
    else {
        return None;
    };
    Some((subquery, alias.as_ref()))
}

fn values_shape<'a>(
    body: &SetExpr,
    alias: Option<&'a TableAlias>,
) -> Option<(usize, Option<&'a TableAlias>)> {
    let SetExpr::Values(values) = body else {
        return None;
    };
    let row = values.rows.first()?;
    if row.iter().any(|expr| {
        matches!(
            unwrap_expr(expr),
            Expr::Wildcard(_) | Expr::QualifiedWildcard(_, _)
        )
    }) {
        return None;
    }
    Some((row.len(), alias))
}

pub(in crate::statements) fn factor_qualifier(factor: &TableFactor) -> Option<String> {
    if let Some(alias) = factor_alias(factor) {
        return Some(crate::idents::ident_key(&alias.name));
    }
    match factor {
        TableFactor::Table { name, .. } | TableFactor::Function { name, .. } => {
            name.0.last()?.as_ident().map(crate::idents::ident_key)
        }
        TableFactor::UNNEST { .. } => Some("unnest".into()),
        TableFactor::XmlTable { .. } => Some("xmltable".into()),
        TableFactor::JsonTable { .. } => Some("json_table".into()),
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
