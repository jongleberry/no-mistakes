use super::super::{LiveColumns, LiveTable};
use super::{apply_event, column_map, create, has_temporary_tables, LiveEntry, QualifyScope};
use crate::codebase::postgres::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_key,
};
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::schema_state::{
    SqlQualifiedName, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeMap;
use std::path::Path;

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

fn collect_file_events(file: &SqlSchemaFileFacts) -> Vec<ReplayEvent<'_>> {
    file.table_events
        .iter()
        .map(|event| ReplayEvent {
            source_order: event.source_order(),
            pos: event.execution_position(),
            kind: ReplayEventKind::Table(event),
        })
        .chain(file.schema_events.iter().filter_map(|event| {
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
        }))
        .collect()
}

pub(super) fn replay_file_events(file: &SqlSchemaFileFacts) -> Vec<ReplayEvent<'_>> {
    let mut events = collect_file_events(file);
    events.sort_by(|l, r| l.pos.cmp(&r.pos).then(l.source_order.cmp(r.source_order)));
    events
}

fn replay_file_events_by_order(file: &SqlSchemaFileFacts) -> Vec<ReplayEvent<'_>> {
    let mut events = collect_file_events(file);
    events.sort_by(|l, r| {
        let l_unk = l.source_order.first() == Some(&usize::MAX);
        let r_unk = r.source_order.first() == Some(&usize::MAX);
        if !l_unk && !r_unk {
            l.source_order.cmp(r.source_order).then(l.pos.cmp(&r.pos))
        } else {
            l.pos.cmp(&r.pos).then(l.source_order.cmp(r.source_order))
        }
    });
    events
}

pub(in super::super::super) fn live_columns_and_temp_prefixes<'a>(
    schema: &[&'a SqlSchemaFileFacts],
) -> (LiveColumns, BTreeMap<&'a Path, BTreeMap<String, LiveEntry>>) {
    live_columns_internal(schema, true)
}

fn live_columns_internal<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    collect_prefixes: bool,
) -> (LiveColumns, BTreeMap<&'a Path, BTreeMap<String, LiveEntry>>) {
    let mut tables: BTreeMap<String, LiveEntry> = BTreeMap::new();
    let mut prefixes = BTreeMap::new();
    for file in schema {
        tables.retain(|key, _| !key.starts_with("pg_temp."));
        if collect_prefixes && has_temporary_tables(file) {
            prefixes.entry(file.path.as_path()).or_insert_with(|| {
                let mut snapshot = tables.clone();
                for entry in snapshot.values_mut() {
                    entry.columns.clear();
                }
                snapshot
            });
        }
        apply_file_tables(&mut tables, file);
    }
    let live = tables
        .into_iter()
        .filter(|(key, _)| !key.starts_with("pg_temp."))
        .map(|(key, entry)| {
            (
                key,
                LiveTable {
                    display: entry.display,
                    columns: entry.columns,
                    created_unqualified: entry.created_unqualified,
                },
            )
        })
        .collect();
    (live, prefixes)
}

fn apply_file_tables(tables: &mut BTreeMap<String, LiveEntry>, file: &SqlSchemaFileFacts) {
    if !file.table_events_collected {
        for table in &file.tables {
            let key = parse_relation_identity(&table.table_name)
                .unwrap_or_else(|| relation_part_key(&table.table_name));
            let qualify_scope = if relation_suffix_key(&key) == key {
                QualifyScope::Any
            } else {
                QualifyScope::None
            };
            tables.insert(
                key,
                LiveEntry {
                    display: table.table_name.clone(),
                    columns: column_map(&table.columns),
                    qualify_scope,
                    created_unqualified: false,
                    on_commit_drop: false,
                },
            );
        }
    }
    for event in replay_file_events_by_order(file) {
        match event.kind {
            ReplayEventKind::Table(table_event) => {
                apply_event(
                    tables,
                    table_event,
                    table_event
                        .search_path()
                        .or_else(|| file.search_path_before(table_event.execution_position())),
                );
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
