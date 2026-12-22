use super::super::catalog::LiveTables;
use super::Policy;
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeMap;
use std::sync::Arc;

mod candidate;
pub(super) use candidate::column_in_set;
pub(super) mod catalogs;
mod targets;
mod unresolved;
pub use catalogs::Catalogs;

pub(super) type SnapshotKey = (usize, usize, Vec<usize>, Option<(usize, usize)>);

pub(super) fn snapshot_key(file: &SqlSchemaFileFacts, line: usize, column: usize) -> SnapshotKey {
    let events = file
        .table_events
        .iter()
        .filter(|event| event.precedes_write(line, column))
        .count();
    let rolled_back: Vec<usize> = file
        .rolled_back_table_events
        .iter()
        .enumerate()
        .filter(|(_, (ev, rb))| ev.precedes_write(line, column) && (line, column) < *rb)
        .map(|(index, _)| index)
        .collect();
    let view_events = super::super::catalog::preceding_view_events(file, line, column);
    let path_change = file.search_path_changes.range(..(line, column)).next_back();
    (
        events,
        view_events,
        rolled_back,
        path_change.map(|(position, _)| *position),
    )
}

pub(super) fn has_history(file: &SqlSchemaFileFacts) -> bool {
    !file.table_events.is_empty()
        || !file.rolled_back_table_events.is_empty()
        || !file.search_path_changes.is_empty()
        || super::super::catalog::has_view_events(file)
}

/// Catalogs for each distinct schema and search path seen by a migration write.
pub(super) fn snapshots(
    schema: &[&SqlSchemaFileFacts],
    file: &SqlSchemaFileFacts,
    statements: &[SqlStatementFileFacts],
    opts: &Policy,
    baseline: &LiveTables<'_>,
) -> BTreeMap<SnapshotKey, Catalogs> {
    let mut by_events = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (line, column) in statements.iter().flat_map(|statement| {
        statement
            .writes
            .iter()
            .map(|write| (write.line, write.column))
    }) {
        let key = snapshot_key(file, line, column);
        if out.contains_key(&key) {
            continue;
        }
        let (base, namespace) = by_events
            .entry((key.0, key.1, key.2.clone()))
            .or_insert_with(|| {
                let tables = super::super::catalog::tables_before(
                    schema, &file.path, line, column, baseline,
                );
                (
                    catalogs::CatalogBase::build(&tables, opts),
                    tables.namespace,
                )
            });
        let search_path = key.3.map(|position| {
            let path = &file.search_path_changes[&position];
            path.schema(namespace.as_deref()).map_or_else(
                || path.clone(),
                |schema| SqlCreationNamespace::Single(schema.to_owned()),
            )
        });
        out.insert(
            key,
            Catalogs {
                base: Arc::clone(base),
                search_path,
            },
        );
    }
    out
}

#[cfg(test)]
mod tests;
