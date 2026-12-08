use super::ops::{add, create, drop_columns};
use super::tables::{existing_key, table_events_for_limit};
use super::{views, Creation, LiveColumn, LiveTables};
use crate::codebase::postgres::idents::relation_suffix_key;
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
                    on_commit_drop: false,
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
    let table_events = table_events_for_limit(file, limit);
    let mut view_events: Vec<_> = file
        .schema_events
        .iter()
        .filter(|event| {
            views::is_view_event(event)
                && limit.is_none_or(|(line, column)| event.precedes_write(line, column))
        })
        .collect();
    view_events.sort_by(|l, r| {
        l.source_order.cmp(&r.source_order).then(l.execution_position().cmp(&r.execution_position()))
    });
    let (mut t_idx, mut v_idx, mut temp_active) = (0, 0, false);
    while t_idx < table_events.len() || v_idx < view_events.len() {
        let take_table = match (table_events.get(t_idx), view_events.get(v_idx)) {
            (Some(t), Some(v)) => {
                (t.source_order(), t.execution_position()) <= (v.source_order.as_slice(), v.execution_position())
            }
            (Some(_), None) => true,
            (None, _) => false,
        };
        if take_table {
            let event = table_events[t_idx];
            t_idx += 1;
            if matches!(event, SqlTableSchemaEvent::Create { temporary, relation_key, .. } if *temporary || relation_key.starts_with("pg_temp.")) {
                temp_active = true;
            }
            let scope = event.search_path().or_else(|| file.search_path_before(event.execution_position()));
            apply_event(tables, event, scope);
        } else {
            let event = view_events[v_idx];
            v_idx += 1;
            views::apply_event(tables, file, event, &mut temp_active);
        }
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
            on_commit_drop,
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
                on_commit_drop: *on_commit_drop,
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
                add(tables, &key, unqualified_table, column.into(), *if_not_exists, *table_if_exists);
                if !*if_not_exists && tables.contains_key(&*key) && relation_suffix_key(&key) != key
                {
                    tables.retire_unresolved_add(&key, Some(&column.name));
                }
            } else if relation_suffix_key(relation_key) == relation_key {
                tables.record_unresolved_mutation(
                    scope,
                    relation_key,
                    Some((&column.name, column.is_generated)),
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
                if relation_suffix_key(relation_key) != relation_key {
                    for col in columns {
                        tables.retire_unresolved_add(relation_key, Some(col));
                    }
                }
            } else if relation_suffix_key(relation_key) == relation_key {
                tables.record_unresolved_mutation(scope, relation_key, None);
            } else {
                for col in columns {
                    tables.retire_unresolved_add(relation_key, Some(col));
                }
            }
        }
        SqlTableSchemaEvent::Drop {
            relation_key,
            unqualified_table,
            on_commit_only,
            ..
        } => {
            if let Some(key) = mutation_key(tables, scope, relation_key)
                .and_then(|key| existing_key(tables, &key, unqualified_table))
            {
                if *on_commit_only
                    && !tables
                        .relations
                        .get(&key)
                        .is_some_and(|table| table.on_commit_drop)
                {
                    return;
                }
                tables.remove(&key);
                tables.retire_unresolved_add(&key, None);
            } else if !*on_commit_only && relation_suffix_key(relation_key) != relation_key {
                tables.retire_unresolved_add(relation_key, None);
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
