use no_mistakes_postgres_engine::generated_replay::{self as replay, Identity, Relation};
use no_mistakes_postgres_engine::SqlSchemaFileFacts;
use no_mistakes_postgres_engine::{SqlColumnMetadata, SqlTableSchemaEvent};
use std::collections::BTreeMap;
use std::sync::Arc;
mod create;
mod permanent;
mod snapshot;
pub(in super::super) use snapshot::tables as snapshot_tables;
mod temporary;
pub use permanent::applied_moves;
pub(in super::super) use permanent::replay_schema;
pub(in super::super) use temporary::{
    has_temporary_tables, has_tracked_temporary_tables, TemporaryCursor,
};
#[cfg(test)]
mod tests;

#[derive(Clone)]
pub(in super::super) struct LiveEntry {
    display: String,
    columns: super::Columns,
    identity: Identity,
}

impl Relation for LiveEntry {
    const RESOLVE_UNIQUE_SCHEMA: bool = false;

    fn identity(&self) -> &Identity {
        &self.identity
    }
    fn identity_mut(&mut self) -> &mut Identity {
        &mut self.identity
    }
}

fn apply_event(
    tables: &mut BTreeMap<String, LiveEntry>,
    event: &SqlTableSchemaEvent,
    file: &SqlSchemaFileFacts,
) -> Option<String> {
    let scope = event
        .search_path()
        .or_else(|| file.search_path_before(event.execution_position()));
    match event {
        event @ SqlTableSchemaEvent::Create { .. } => create::apply(tables, event, file),
        SqlTableSchemaEvent::SetSchema {
            relation_key,
            schema,
            if_exists,
            ..
        } => {
            let (key, moved) =
                replay::move_table(tables, scope, None, relation_key, schema, *if_exists)?;
            if moved {
                tables.get_mut(&key)?.display = key.clone();
            }
            Some(key)
        }
        SqlTableSchemaEvent::AddColumn {
            table,
            relation_key,
            column,
            if_not_exists,
            table_if_exists,
            ..
        } => {
            let target = replay::mutation_key(tables, scope, None, relation_key)?;
            let key = replay::alter_key(tables, &target, *table_if_exists)?;
            let entry = tables.entry(key.clone()).or_insert_with(|| LiveEntry {
                display: table.clone(),
                columns: Default::default(),
                identity: Identity::inferred(&key),
            });
            if !*if_not_exists || !entry.columns.contains_key(&column.name) {
                Arc::make_mut(&mut entry.columns).insert(column.name.clone(), column.clone());
            }
            Some(key)
        }
        SqlTableSchemaEvent::DropColumn {
            if_exists,
            relation_key,
            columns,
            cascade,
            ..
        } => replay::mutation_key(tables, scope, None, relation_key)
            .and_then(|key| drop_columns(tables, &key, columns, *cascade, *if_exists)),
        SqlTableSchemaEvent::Drop {
            if_exists,
            relation_key,
            on_commit_only,
            ..
        } => {
            let key = replay::mutation_key(tables, scope, None, relation_key)?;
            replay::drop_table(tables, &key, *on_commit_only, *if_exists)
        }
    }
}

fn drop_columns(
    tables: &mut BTreeMap<String, LiveEntry>,
    relation_key: &str,
    columns: &[String],
    cascade: bool,
    guarded: bool,
) -> Option<String> {
    let key = replay::alter_key(tables, relation_key, guarded)?;
    let live_table = Arc::make_mut(&mut tables.get_mut(&key)?.columns);
    let removed = replay::removed_columns(
        columns,
        cascade,
        live_table
            .iter()
            .map(|(name, meta)| (name.as_str(), meta.generated_source_columns.as_slice())),
    );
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

fn column_map(columns: &[SqlColumnMetadata]) -> super::Columns {
    columns
        .iter()
        .map(|column| (column.name.clone(), column.clone()))
        .collect::<BTreeMap<_, _>>()
        .into()
}
