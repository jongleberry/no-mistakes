use super::{expand_projection, known_columns, pg_ident};
use crate::{idents::ident_key, implicit_output_label, schema_state::SchemaState};
use sqlparser::ast::{Ident, ObjectName, Query, SelectItem, SetExpr, TableAlias};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Layouts = BTreeMap<String, Option<Vec<Ident>>>;

pub(super) fn expand(
    state: &SchemaState,
    query: &mut Query,
    outer: &Layouts,
) -> Result<(), Option<String>> {
    let Some(with) = &mut query.with else {
        return expand_projection(state, query, outer).ok_or_else(|| super::unavailable(query));
    };
    if with.recursive {
        return Err(super::unavailable(query));
    }
    let mut local = outer.clone();
    for cte in &mut with.cte_tables {
        expand(state, &mut cte.query, &local)?;
        // Even an unknown layout shadows the outer CTE with this name.
        local.insert(ident_key(&cte.alias.name), layout(&cte.query, &cte.alias));
    }
    expand_projection(state, query, &local).ok_or_else(|| super::unavailable(query))
}

fn layout(query: &Query, alias: &TableAlias) -> Option<Vec<Ident>> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    if alias.columns.len() > select.projection.len() {
        return None;
    }
    select
        .projection
        .iter()
        .enumerate()
        .map(|(index, item)| {
            if let Some(column) = alias.columns.get(index) {
                return Some(column.name.clone());
            }
            match item {
                SelectItem::ExprWithAlias { alias, .. } => Some(alias.clone()),
                SelectItem::UnnamedExpr(expr) => Some(pg_ident(&implicit_output_label(expr)?)),
                _ => None,
            }
        })
        .collect()
}

pub(super) fn source(
    state: &SchemaState,
    name: &ObjectName,
    alias: Option<&TableAlias>,
    ctes: &Layouts,
) -> Option<(super::super::RelationKey, Vec<Ident>)> {
    let (key, mut columns) = match name.0.as_slice() {
        [cte] => {
            let name = ident_key(cte.as_ident()?);
            let columns = ctes.get(&name)?.clone()?;
            ((String::new(), name), columns)
        }
        [schema, table] => {
            // A later ADD COLUMN can collide with a positional table alias.
            // Only CTE inputs have a frozen layout for the lifetime of this query.
            if alias.is_some_and(|alias| !alias.columns.is_empty()) {
                return None;
            }
            let key = (ident_key(schema.as_ident()?), ident_key(table.as_ident()?));
            let columns = known_columns(state, &key)?;
            (key, columns)
        }
        _ => return None,
    };
    if let Some(alias) = alias {
        if alias.columns.len() > columns.len() {
            return None;
        }
        for (column, rename) in columns.iter_mut().zip(&alias.columns) {
            *column = rename.name.clone();
        }
    }
    let mut seen = BTreeSet::new();
    (!columns.is_empty() && columns.iter().all(|column| seen.insert(ident_key(column))))
        .then_some((key, columns))
}
