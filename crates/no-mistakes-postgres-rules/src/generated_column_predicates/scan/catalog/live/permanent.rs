mod moves;
use super::super::{LiveColumns, LiveTable};
use super::{apply_event, column_map, create, has_temporary_tables, Identity, LiveEntry};
use moves::{record, rolled_back, Applied};
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_part_key};
use no_mistakes_postgres_sql::schema_state::{
    SqlQualifiedName, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Copy)]
pub(super) struct ReplayEvent<'a> {
    pub(super) source_order: &'a [usize],
    pub(super) pos: (usize, usize),
    pub(super) kind: ReplayEventKind<'a>,
}

#[derive(Clone, Copy)]
pub(super) enum ReplayEventKind<'a> {
    Table(&'a SqlTableSchemaEvent),
    Rename {
        table: &'a SqlQualifiedName,
        new: &'a str,
        search_path: Option<&'a SqlCreationNamespace>,
    },
}

pub(super) fn rename_event(
    event: &no_mistakes_postgres_sql::schema_state::SqlSchemaEvent,
) -> Option<ReplayEvent<'_>> {
    let SqlSchemaEventKind::AlterTable {
        table,
        mutation: SqlSchemaTableMutation::RenameTable { new },
        ..
    } = &event.kind
    else {
        return None;
    };
    Some(ReplayEvent {
        source_order: &event.source_order,
        pos: event.execution_position(),
        kind: ReplayEventKind::Rename {
            table,
            new,
            search_path: event.search_path.as_ref(),
        },
    })
}
fn collect_file_events(file: &SqlSchemaFileFacts) -> Vec<ReplayEvent<'_>> {
    file.table_events
        .iter()
        .map(|event| ReplayEvent {
            source_order: event.source_order(),
            pos: event.execution_position(),
            kind: ReplayEventKind::Table(event),
        })
        .chain(file.schema_events.iter().filter_map(rename_event))
        .collect()
}

pub(super) fn replay_file_events(file: &SqlSchemaFileFacts) -> Vec<ReplayEvent<'_>> {
    let mut events = collect_file_events(file);
    events.sort_by(|l, r| l.pos.cmp(&r.pos).then(l.source_order.cmp(r.source_order)));
    events
}

pub fn applied_moves<'a>(schema: &[&'a SqlSchemaFileFacts]) -> Applied<'a> {
    let mut applied = Applied::new();
    if schema.iter().any(|file| has_moves(file)) {
        live_columns_internal(schema, false, &mut applied, BTreeMap::new());
    }
    applied
}

pub(in super::super::super) fn replay_schema<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    applied: &mut Applied<'a>,
    snapshots: &[&no_mistakes_postgres_engine::SchemaCatalog],
) -> (LiveColumns, BTreeMap<&'a Path, BTreeMap<String, LiveEntry>>) {
    live_columns_internal(schema, true, applied, super::snapshot::tables(snapshots))
}

fn live_columns_internal<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    collect_prefixes: bool,
    applied: &mut Applied<'a>,
    mut tables: BTreeMap<String, LiveEntry>,
) -> (LiveColumns, BTreeMap<&'a Path, BTreeMap<String, LiveEntry>>) {
    let mut prefixes = BTreeMap::new();
    // Query-only inputs before any DDL use the completed schema. Once
    // replay starts, later destructive changes must not erase earlier uses.
    let last_change = schema.iter().rposition(|file| {
        file.table_events.iter().any(|event| {
            matches!(
                event,
                SqlTableSchemaEvent::SetSchema { .. }
                    | SqlTableSchemaEvent::Drop { .. }
                    | SqlTableSchemaEvent::DropColumn { .. }
            )
        }) || file
            .schema_events
            .iter()
            .any(|event| rename_event(event).is_some())
    });
    for (index, file) in schema.iter().enumerate() {
        tables.retain(|key, _| !key.starts_with("pg_temp."));
        let through_change = last_change.is_some_and(|last| index <= last)
            && (!tables.is_empty() || !file.table_events.is_empty());
        if collect_prefixes && (through_change || has_transient(file) || has_temporary_tables(file))
        {
            prefixes
                .entry(file.path.as_path())
                .or_insert_with(|| tables.clone());
        }
        apply_file_tables(&mut tables, file, applied);
    }
    moves::seed_reports(schema, &tables, &mut prefixes);
    (permanent_columns(tables), prefixes)
}

pub(super) fn permanent_columns(tables: BTreeMap<String, LiveEntry>) -> LiveColumns {
    tables
        .into_iter()
        .filter(|(key, _)| !key.starts_with("pg_temp."))
        .map(|(key, entry)| {
            (
                key,
                LiveTable {
                    display: entry.display,
                    columns: entry.columns,
                    created_unqualified: entry.identity.visible_by_bare,
                },
            )
        })
        .collect()
}

fn apply_file_tables<'a>(
    tables: &mut BTreeMap<String, LiveEntry>,
    file: &'a SqlSchemaFileFacts,
    applied: &mut Applied<'a>,
) {
    if !file.table_events_collected {
        for table in &file.tables {
            let key = parse_relation_identity(&table.table_name)
                .unwrap_or_else(|| relation_part_key(&table.table_name));
            let identity = Identity::inferred(&key);
            tables.insert(
                key,
                LiveEntry {
                    display: table.table_name.clone(),
                    columns: column_map(&table.columns),
                    identity,
                },
            );
        }
    }
    for (event, transient) in moves::ordered(file) {
        match event.kind {
            ReplayEventKind::Table(table_event) => {
                if transient {
                    rolled_back(tables, file, table_event, applied);
                } else {
                    record(tables, file, table_event, applied);
                }
            }
            ReplayEventKind::Rename {
                table,
                new,
                search_path,
            } => {
                create::apply_rename(
                    tables,
                    search_path.or_else(|| file.search_path_before(event.pos)),
                    table,
                    new,
                );
            }
        }
    }
}

pub(super) fn has_moves(file: &SqlSchemaFileFacts) -> bool {
    file.table_events
        .iter()
        .chain(file.rolled_back_table_events.iter().map(|(event, _)| event))
        .any(|event| matches!(event, SqlTableSchemaEvent::SetSchema { .. }))
}

pub(super) fn starts_history(file: &SqlSchemaFileFacts) -> bool {
    file.table_events.iter().any(|event| {
        matches!(event, SqlTableSchemaEvent::Create { .. })
            && !no_mistakes_postgres_engine::generated_replay::creates_temporary(event)
    })
}
pub(super) fn has_transient(file: &SqlSchemaFileFacts) -> bool {
    !file.rolled_back_table_events.is_empty() || !file.rolled_back_renames.is_empty()
}
