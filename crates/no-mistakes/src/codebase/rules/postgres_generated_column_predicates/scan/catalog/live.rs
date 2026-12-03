use super::{LiveColumns, LiveTable};
use crate::codebase::postgres::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_key, resolve_live_relation_key,
};
use crate::codebase::postgres::{SqlColumnMetadata, SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::{BTreeMap, BTreeSet};
struct LiveEntry {
    display: String,
    columns: BTreeMap<String, SqlColumnMetadata>,
    can_qualify: bool,
}

pub(in super::super) fn live_columns(schema: &[&SqlSchemaFileFacts]) -> LiveColumns {
    let mut tables: BTreeMap<String, LiveEntry> = BTreeMap::new();
    for file in schema {
        if !file.table_events_collected {
            for table in &file.tables {
                let key = parse_relation_identity(&table.table_name)
                    .unwrap_or_else(|| relation_part_key(&table.table_name));
                let can_qualify = relation_suffix_key(&key) == key;
                tables.insert(
                    key,
                    LiveEntry {
                        display: table.table_name.clone(),
                        columns: column_map(&table.columns),
                        can_qualify,
                    },
                );
            }
        }
        for event in &file.table_events {
            apply_event(&mut tables, event);
        }
    }
    tables
        .into_iter()
        .filter(|(key, _)| !key.starts_with("pg_temp."))
        .map(|(key, entry)| {
            (
                key,
                LiveTable {
                    display: entry.display,
                    columns: entry.columns,
                },
            )
        })
        .collect()
}

fn apply_event(tables: &mut BTreeMap<String, LiveEntry>, event: &SqlTableSchemaEvent) {
    match event {
        SqlTableSchemaEvent::Create {
            table,
            relation_key,
            unqualified_table,
            temporary,
            if_not_exists,
            columns,
            ..
        } => {
            let key = if *temporary && !relation_key.starts_with("pg_temp.") {
                format!("pg_temp.{relation_key}")
            } else {
                relation_key.clone()
            };
            if *if_not_exists {
                let base = relation_part_key(unqualified_table);
                let existing = if key == base {
                    tables.contains_key(&key) || tables.contains_key(&format!("public.{key}"))
                } else {
                    tables.contains_key(&key)
                        || (key == format!("public.{base}") && tables.contains_key(&base))
                };
                if existing {
                    return;
                }
            }
            let can_qualify = relation_suffix_key(&key) == key;
            tables.insert(
                key,
                LiveEntry {
                    display: table.clone(),
                    columns: column_map(columns),
                    can_qualify,
                },
            );
        }
        SqlTableSchemaEvent::AddColumn {
            table,
            relation_key,
            unqualified_table,
            column,
            if_not_exists,
            table_if_exists,
            ..
        } => {
            let Some(key) = existing_key(tables, relation_key, unqualified_table) else {
                return;
            };
            if *table_if_exists && !tables.contains_key(&key) {
                return;
            }
            let can_qualify = relation_suffix_key(&key) == key;
            let entry = tables.entry(key).or_insert_with(|| LiveEntry {
                display: table.clone(),
                columns: BTreeMap::new(),
                can_qualify,
            });
            if !*if_not_exists || !entry.columns.contains_key(&column.name) {
                entry.columns.insert(column.name.clone(), column.clone());
            }
        }
        SqlTableSchemaEvent::DropColumn {
            relation_key,
            unqualified_table,
            columns,
            cascade,
            ..
        } => drop_columns(tables, relation_key, unqualified_table, columns, *cascade),
        SqlTableSchemaEvent::Drop {
            relation_key,
            unqualified_table,
            ..
        } => {
            if let Some(key) = existing_key(tables, relation_key, unqualified_table) {
                tables.remove(&key);
            }
        }
    }
}

fn drop_columns(
    tables: &mut BTreeMap<String, LiveEntry>,
    relation_key: &str,
    unqualified: &str,
    columns: &[String],
    cascade: bool,
) {
    let Some(live_table) = existing_key(tables, relation_key, unqualified)
        .and_then(|key| tables.get_mut(&key))
        .map(|entry| &mut entry.columns)
    else {
        return;
    };
    let mut removed: BTreeSet<String> = columns.iter().cloned().collect();
    if cascade {
        loop {
            let before = removed.len();
            for (name, meta) in live_table.iter() {
                if !removed.contains(name)
                    && meta
                        .generated_source_columns
                        .iter()
                        .any(|arg| removed.contains(arg))
                {
                    removed.insert(name.clone());
                }
            }
            if removed.len() == before {
                break;
            }
        }
    }
    let dropped_pk = removed.iter().any(|column| {
        live_table
            .get(column)
            .is_some_and(|meta| meta.is_primary_key)
    });
    for column in &removed {
        live_table.remove(column);
    }
    if dropped_pk {
        for meta in live_table.values_mut() {
            meta.is_primary_key = false;
        }
    }
}

fn existing_key(
    tables: &mut BTreeMap<String, LiveEntry>,
    key: &str,
    unqualified: &str,
) -> Option<String> {
    let keys: Vec<_> = tables.keys().map(String::as_str).collect();
    let resolved = resolve_live_relation_key(
        &keys,
        |base| tables.get(base).is_some_and(|table| table.can_qualify),
        key,
        unqualified,
    )?;
    if resolved != key && relation_suffix_key(key) != key {
        if let Some(entry) = tables.remove(&resolved) {
            tables.insert(key.to_owned(), entry);
            return Some(key.to_owned());
        }
    }
    Some(resolved)
}

fn column_map(columns: &[SqlColumnMetadata]) -> BTreeMap<String, SqlColumnMetadata> {
    columns
        .iter()
        .map(|column| (column.name.clone(), column.clone()))
        .collect()
}
