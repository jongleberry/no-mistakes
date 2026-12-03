use super::{LiveColumn, LiveTable, LiveTables};
use crate::codebase::postgres::idents::resolve_live_creation_key;
use crate::codebase::postgres::SqlColumnMetadata;
use std::borrow::Cow;
use std::collections::BTreeSet;

impl<'a> From<&'a SqlColumnMetadata> for LiveColumn<'a> {
    fn from(column: &'a SqlColumnMetadata) -> Self {
        Self {
            name: &column.name,
            generated: column.is_generated,
            generated_after_guard: None,
            generated_sources: Cow::Borrowed(&column.generated_source_columns),
        }
    }
}

pub(super) fn create<'a>(
    tables: &mut LiveTables<'a>,
    key: &'a str,
    name: &'a str,
    columns: &'a [SqlColumnMetadata],
    if_not_exists: bool,
    temporary: bool,
    complete: bool,
) {
    let temporary_namespace = key.starts_with("pg_temp.");
    let key = if temporary && !temporary_namespace {
        format!("pg_temp.{key}")
    } else {
        key.to_string()
    };
    if if_not_exists
        && resolve_live_creation_key(
            tables.keys().map(String::as_str),
            |base| tables.get(base).is_some_and(|table| table.can_qualify),
            &key,
            name,
        )
        .is_some_and(|existing| tables.contains_key(&existing))
    {
        return;
    }
    let can_qualify = crate::codebase::postgres::idents::relation_suffix_key(&key) == key;
    tables.insert(
        key,
        LiveTable {
            name,
            columns: columns.iter().map(LiveColumn::from).collect(),
            complete,
            ordered: complete,
            catalog_order: None,
            unreplayed_drops: Default::default(),
            temporary: temporary || temporary_namespace,
            can_qualify,
        },
    );
}

pub(super) fn add<'a>(
    tables: &mut LiveTables<'a>,
    key: &'a str,
    table: &'a str,
    column: LiveColumn<'a>,
    if_not_exists: bool,
    table_if_exists: bool,
) {
    let Some(key) = existing_key(tables, key, table) else {
        return;
    };
    if table_if_exists && !tables.contains_key(&key) {
        return;
    }
    let entry = tables.entry(key.clone()).or_insert_with(|| LiveTable {
        name: table,
        columns: Vec::new(),
        complete: false,
        ordered: false,
        catalog_order: None,
        unreplayed_drops: Default::default(),
        temporary: key.starts_with("pg_temp."),
        can_qualify: true,
    });
    let name = column.name;
    if let Some(existing) = entry.columns.iter_mut().find(|column| column.name == name) {
        if !if_not_exists {
            *existing = column;
        } else if let Some(generated) = existing.generated_after_guard.take() {
            existing.generated = generated;
        }
    } else if let Some((order, &slot)) = entry
        .catalog_order
        .as_ref()
        .and_then(|order| order.get(name).map(|slot| (order, slot)))
    {
        let at = entry
            .columns
            .iter()
            .position(|prior| order.get(prior.name).is_some_and(|&prior| prior > slot))
            .unwrap_or(entry.columns.len());
        entry.columns.insert(at, column);
    } else {
        if !entry.guards_applied() {
            entry.ordered = false;
        }
        entry.columns.push(column);
    }
}

pub(super) fn drop_columns(
    tables: &mut LiveTables<'_>,
    key: &str,
    table: &str,
    columns: &[String],
    cascade: bool,
) {
    let Some(key) = existing_key(tables, key, table) else {
        return;
    };
    let Some(entry) = tables.get_mut(&key) else {
        return;
    };
    let mut removed: BTreeSet<_> = columns.iter().map(String::as_str).collect();
    if cascade {
        entry.complete = false;
        entry.ordered = false;
        let dependent = entry.columns.iter().filter(|column| {
            column
                .generated_sources
                .iter()
                .any(|source| removed.contains(source.as_str()))
        });
        removed.extend(dependent.map(|column| column.name).collect::<Vec<_>>());
    }
    entry
        .columns
        .retain(|column| !removed.contains(column.name));
    for name in removed {
        entry.unreplayed_drops.remove(name);
        if let Some(order) = entry.catalog_order.as_mut() {
            std::sync::Arc::make_mut(order).remove(name);
        }
    }
}

pub(super) fn existing_key(
    tables: &LiveTables<'_>,
    key: &str,
    unqualified: &str,
) -> Option<String> {
    let keys: Vec<_> = tables.keys().map(String::as_str).collect();
    crate::codebase::postgres::idents::resolve_live_relation_key(
        &keys,
        |base| tables.get(base).is_some_and(|table| table.can_qualify),
        key,
        unqualified,
    )
}
