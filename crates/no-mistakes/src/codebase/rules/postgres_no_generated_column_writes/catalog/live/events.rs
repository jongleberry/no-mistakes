use super::ops::{add, create, drop_columns, Creation};
use super::tables::existing_key;
use super::{LiveColumn, LiveTables};
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::borrow::Cow;

pub(super) fn apply_file<'a>(
    tables: &mut LiveTables<'a>,
    file: &'a SqlSchemaFileFacts,
    limit: Option<(usize, usize)>,
) {
    if !file.table_events_collected {
        // Public Rust callers can supply the original facts without ordered events.
        for table in &file.tables {
            create(
                tables,
                &table.table_name,
                &table.table_name,
                &table.columns,
                Creation {
                    if_not_exists: false,
                    temporary: false,
                    complete: true,
                    namespace: &SqlCreationNamespace::Ambient,
                },
            );
        }
        for column in &file.add_columns {
            add(
                tables,
                &column.table_name,
                &column.unqualified_table_name,
                LiveColumn {
                    name: &column.column_name,
                    generated: column.is_generated,
                    generated_after_guard: None,
                    generated_sources: Cow::default(),
                },
                false,
                false,
            );
        }
        return;
    }
    for event in &file.table_events {
        if limit.is_some_and(|(line, column)| !event.precedes_write(line, column)) {
            continue;
        }
        apply_event(tables, event, file.search_path_before(event.position()));
    }
}

fn apply_event<'a>(
    tables: &mut LiveTables<'a>,
    event: &'a SqlTableSchemaEvent,
    scope: Option<&SqlCreationNamespace>,
) {
    match event {
        SqlTableSchemaEvent::Create {
            relation_key,
            unqualified_table,
            columns,
            temporary,
            if_not_exists,
            columns_complete,
            creation_namespace,
            ..
        } => create(
            tables,
            relation_key,
            unqualified_table,
            columns,
            Creation {
                if_not_exists: *if_not_exists,
                temporary: *temporary,
                complete: *columns_complete,
                namespace: creation_namespace,
            },
        ),
        SqlTableSchemaEvent::AddColumn {
            relation_key,
            unqualified_table,
            column,
            if_not_exists,
            table_if_exists,
            ..
        } => {
            if let Some(key) = mutation_key(tables, scope, relation_key) {
                add(
                    tables,
                    &key,
                    unqualified_table,
                    column.into(),
                    *if_not_exists,
                    *table_if_exists,
                );
            }
        }
        SqlTableSchemaEvent::DropColumn {
            relation_key,
            unqualified_table,
            columns,
            cascade,
            ..
        } => {
            if let Some(key) = mutation_key(tables, scope, relation_key) {
                drop_columns(tables, &key, unqualified_table, columns, *cascade);
            }
        }
        SqlTableSchemaEvent::Drop {
            relation_key,
            unqualified_table,
            ..
        } => {
            if let Some(key) = mutation_key(tables, scope, relation_key)
                .and_then(|key| existing_key(tables, &key, unqualified_table))
            {
                tables.remove(&key);
            }
        }
    }
}

fn mutation_key<'a>(
    tables: &LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    key: &'a str,
) -> Option<Cow<'a, str>> {
    SqlCreationNamespace::mutation_key(scope, key, tables.namespace.as_deref(), |key| {
        tables.contains_key(key)
    })
}
