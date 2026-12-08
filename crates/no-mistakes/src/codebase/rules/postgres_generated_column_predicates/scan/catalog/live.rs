use crate::codebase::postgres::idents::{relation_part_key, relation_suffix_key};
use crate::codebase::postgres::{SqlColumnMetadata, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};
mod create;
use create::{existing_key, mutation_target};
mod permanent;
mod temporary;
pub(in super::super) use permanent::live_columns_and_temp_prefixes;
pub(in super::super) use temporary::{
    has_temporary_tables, has_tracked_temporary_tables, TemporaryCursor,
};
#[cfg(test)]
mod tests;

#[derive(Clone)]
enum QualifyScope {
    None,
    Any,
    Ordered(Vec<String>),
}

impl QualifyScope {
    fn can_qualify_to(&self, schema: &str) -> bool {
        match self {
            Self::None => false,
            Self::Any => true,
            Self::Ordered(schemas) => schemas.iter().any(|s| relation_part_key(s) == schema),
        }
    }

    fn is_ambient(&self) -> bool {
        matches!(self, Self::Any)
    }
}

#[derive(Clone)]
pub(in super::super) struct LiveEntry {
    display: String,
    columns: BTreeMap<String, SqlColumnMetadata>,
    qualify_scope: QualifyScope,
    created_unqualified: bool,
    on_commit_drop: bool,
}

fn apply_event(
    tables: &mut BTreeMap<String, LiveEntry>,
    event: &SqlTableSchemaEvent,
    scope: Option<&SqlCreationNamespace>,
) -> Option<String> {
    match event {
        event @ SqlTableSchemaEvent::Create { .. } => create::apply(tables, event),
        SqlTableSchemaEvent::AddColumn {
            table,
            relation_key,
            unqualified_table,
            column,
            if_not_exists,
            table_if_exists,
            ..
        } => {
            let key = mutation_target(tables, scope, relation_key)
                .and_then(|key| existing_key(tables, &key, unqualified_table))?;
            if *table_if_exists && !tables.contains_key(&key) {
                return None;
            }
            let qualify_scope = if relation_suffix_key(&key) == key {
                QualifyScope::Any
            } else {
                QualifyScope::None
            };
            let entry = tables.entry(key.clone()).or_insert_with(|| LiveEntry {
                display: table.clone(),
                columns: BTreeMap::new(),
                qualify_scope,
                created_unqualified: false,
                on_commit_drop: false,
            });
            if !*if_not_exists || !entry.columns.contains_key(&column.name) {
                entry.columns.insert(column.name.clone(), column.clone());
            }
            Some(key)
        }
        SqlTableSchemaEvent::DropColumn {
            relation_key,
            unqualified_table,
            columns,
            cascade,
            ..
        } => mutation_target(tables, scope, relation_key)
            .and_then(|key| drop_columns(tables, &key, unqualified_table, columns, *cascade)),
        SqlTableSchemaEvent::Drop {
            relation_key,
            unqualified_table,
            on_commit_only,
            ..
        } => {
            let key = mutation_target(tables, scope, relation_key)
                .and_then(|key| existing_key(tables, &key, unqualified_table))?;
            if *on_commit_only && !tables.get(&key).is_some_and(|e| e.on_commit_drop) {
                return None;
            }
            tables.remove(&key);
            Some(key)
        }
    }
}

fn drop_columns(
    tables: &mut BTreeMap<String, LiveEntry>,
    relation_key: &str,
    unqualified: &str,
    columns: &[String],
    cascade: bool,
) -> Option<String> {
    let key = existing_key(tables, relation_key, unqualified)?;
    let live_table = &mut tables.get_mut(&key)?.columns;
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
    Some(key)
}

fn column_map(columns: &[SqlColumnMetadata]) -> BTreeMap<String, SqlColumnMetadata> {
    columns
        .iter()
        .map(|column| (column.name.clone(), column.clone()))
        .collect()
}
