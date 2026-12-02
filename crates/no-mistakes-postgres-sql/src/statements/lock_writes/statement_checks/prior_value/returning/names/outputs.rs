use crate::idents::ident_key;
use crate::output_label::implicit_output_label;
use sqlparser::ast::{SelectItem, SetExpr, TableFactor, Values};

pub(super) fn derived_columns(factor: &TableFactor) -> Option<Vec<String>> {
    let TableFactor::Derived {
        subquery, alias, ..
    } = factor
    else {
        return None;
    };
    let mut labels = match leftmost(&subquery.body) {
        SetExpr::Select(select) => select
            .projection
            .iter()
            .map(item_label)
            .collect::<Option<Vec<_>>>()?,
        SetExpr::Values(values) => values_labels(values),
        _ => return None,
    };
    if let Some(alias) = alias {
        for (label, column) in labels.iter_mut().zip(&alias.columns) {
            *label = ident_key(&column.name);
        }
    }
    Some(labels)
}

pub(super) fn values_labels(values: &Values) -> Vec<String> {
    (1..=values.rows.first().map_or(0, |row| row.len()))
        .map(|number| format!("column{number}"))
        .collect()
}

pub(super) fn leftmost(mut body: &SetExpr) -> &SetExpr {
    loop {
        match body {
            SetExpr::Query(query) => body = &query.body,
            SetExpr::SetOperation { left, .. } => body = left,
            _ => return body,
        }
    }
}

pub(super) fn item_label(item: &SelectItem) -> Option<String> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(ident_key(alias)),
        SelectItem::UnnamedExpr(expr) => implicit_output_label(expr),
        _ => None,
    }
}
