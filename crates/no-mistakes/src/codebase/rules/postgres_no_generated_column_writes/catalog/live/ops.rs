use super::tables::alter_key;
use super::{Creation, LiveColumn, LiveTable, LiveTables};
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::SqlColumnMetadata;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeSet;

pub(super) fn create<'a>(
    tables: &mut LiveTables<'a>,
    key: &'a str,
    name: &'a str,
    columns: &'a [SqlColumnMetadata],
    creation: Creation<'_>,
) {
    let if_not_exists = creation.if_not_exists;
    let temporary = creation.temporary;
    let complete = creation.complete;
    let bare = relation_suffix_key(key);
    let temporary = temporary || key.starts_with("pg_temp.");
    let namespace = if temporary {
        Some("pg_temp")
    } else {
        creation.namespace.schema(tables.namespace.as_deref())
    };
    let visible_by_bare = !temporary && key == bare && namespace.is_some();
    let target = match namespace {
        Some(schema) if key == bare => format!("{schema}.{key}"),
        _ => key.to_owned(),
    };
    let ambient_namespace = matches!(creation.namespace, SqlCreationNamespace::Ambient);
    if if_not_exists {
        if !temporary && tables.view_occupies(&target, bare) {
            return;
        }
        if let Some(existing) = tables.get_mut(&target) {
            if target != bare
                || (ambient_namespace && existing.can_qualify)
                || existing.creation_uncertain
            {
                existing.visible_by_bare |= visible_by_bare;
                return;
            }
        }
    }
    let creation_uncertain = if_not_exists
        && !temporary
        && (tables.view_has_ambiguous_match(&target, bare)
            || if target == bare {
                tables.keys().any(|existing| {
                    !existing.starts_with("pg_temp.") && relation_suffix_key(existing) == bare
                })
            } else {
                tables.contains_key(bare)
            });
    let can_qualify = ambient_namespace && target == bare && !creation_uncertain;
    if !if_not_exists && !temporary {
        tables.retire_unresolved_add(&target, None);
    }
    tables.insert(
        target,
        LiveTable {
            name,
            columns: if creation_uncertain {
                Vec::new()
            } else {
                columns.iter().map(LiveColumn::from).collect()
            },
            complete,
            ordered: complete,
            catalog_order: None,
            unreplayed_drops: Default::default(),
            temporary,
            on_commit_drop: temporary && creation.on_commit_drop,
            can_qualify,
            creation_uncertain,
            visible_by_bare,
        },
    );
}

pub(super) fn add<'a>(
    tables: &mut LiveTables<'a>,
    key: &str,
    table: &'a str,
    column: LiveColumn<'a>,
    if_not_exists: bool,
    table_if_exists: bool,
) {
    let bare = relation_suffix_key(key);
    if table_if_exists
        && key != bare
        && !tables.contains_key(key)
        && !(key == format!("public.{bare}") && tables.get(bare).is_some_and(|t| t.can_qualify))
    {
        return;
    }
    let Some(key) = alter_key(tables, key, table) else {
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
        on_commit_drop: false,
        can_qualify: key == relation_suffix_key(&key),
        creation_uncertain: false,
        visible_by_bare: false,
    });
    if entry.creation_uncertain && if_not_exists {
        return;
    }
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
        if at < entry.columns.len()
            && entry.columns[at..]
                .iter()
                .any(|prior| !order.contains_key(prior.name))
        {
            entry.ordered = false;
        }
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
    let Some(key) = alter_key(tables, key, table) else {
        return;
    };
    let mut removed_owned: Vec<String> = columns.to_vec();
    if let Some(entry) = tables.get_mut(&key) {
        let mut removed: BTreeSet<_> = columns.iter().map(String::as_str).collect();
        if cascade {
            if !entry.complete || entry.columns.iter().any(|column| removed.contains(column.name)) {
                entry.complete = false;
                entry.ordered = false;
            }
            let dependent = entry.columns.iter().filter(|column| {
                column
                    .generated_sources
                    .iter()
                    .any(|source| removed.contains(source.as_str()))
            });
            let extras: Vec<_> = dependent.map(|column| column.name).collect();
            for &name in &extras {
                if !removed_owned.iter().any(|existing| existing == name) {
                    removed_owned.push(name.to_owned());
                }
            }
            removed.extend(extras);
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
    for name in &removed_owned {
        tables.retire_unresolved_add(&key, Some(name));
    }
}
