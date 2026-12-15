use super::ops::{add, create, drop_columns};
use super::replay;
use super::tables::table_events_for_limit;
use super::{views, Creation, LiveColumn, LiveTables};
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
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
                    alternate_sources: Vec::new(),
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
        l.source_order
            .cmp(&r.source_order)
            .then(l.execution_position().cmp(&r.execution_position()))
    });
    let (mut t_idx, mut v_idx, mut temp_active) = (0, 0, false);
    while t_idx < table_events.len() || v_idx < view_events.len() {
        let take_table = match (table_events.get(t_idx), view_events.get(v_idx)) {
            (Some(t), Some(v)) => {
                (t.source_order(), t.execution_position())
                    <= (v.source_order.as_slice(), v.execution_position())
            }
            (Some(_), None) => true,
            (None, _) => false,
        };
        if take_table {
            let event = table_events[t_idx];
            t_idx += 1;
            if replay::creates_temporary(event) {
                temp_active = true;
            }
            apply_event(tables, event, file);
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
    file: &SqlSchemaFileFacts,
) {
    let scope = event
        .search_path()
        .or_else(|| file.search_path_before(event.execution_position()));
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
                namespace: &replay::creation_namespace(file, event, creation_namespace),
            },
        ),
        SqlTableSchemaEvent::SetSchema { relation_key, schema, if_exists, .. } => {
            tables.pending_sources.retain(|(pending, _)| !std::ptr::eq(*pending, event));
            if replay::move_table(&mut tables.relations, scope, tables.namespace.as_deref(), relation_key, schema, *if_exists).is_none() {
                tables.unresolved_move(relation_key, schema, scope);
            }
        }
        SqlTableSchemaEvent::AddColumn {
            relation_key,
            unqualified_table,
            column,
            if_not_exists,
            table_if_exists,
            ..
        } => {
            if let Some(key) = tables.column_target(
                scope,
                relation_key,
                Some((&column.name, column.is_generated)),
                *if_not_exists,
                *table_if_exists,
            ) {
                add(
                    tables,
                    &key,
                    unqualified_table,
                    column.into(),
                    *if_not_exists,
                    *table_if_exists,
                );
                if !*if_not_exists && tables.contains_key(&*key) && relation_suffix_key(&key) != key
                {
                    tables.retire_unresolved_add(&key, Some(&column.name));
                }
            }
        }
        SqlTableSchemaEvent::DropColumn {
            if_exists,
            relation_key,
            columns,
            cascade,
            ..
        } => {
            if let Some(key) = tables.column_target(scope, relation_key, None, false, false) {
                tables.note_guarded_drop(&key, *if_exists, false);
                drop_columns(tables, &key, columns, *cascade, *if_exists);
                if relation_suffix_key(relation_key) != relation_key {
                    for col in columns {
                        tables.retire_unresolved_add(relation_key, Some(col));
                    }
                }
            } else {
                for col in columns {
                    tables.retire_unresolved_add(relation_key, Some(col));
                }
            }
        }
        SqlTableSchemaEvent::Drop {
            if_exists,
            relation_key,
            on_commit_only,
            ..
        } => {
            if let Some(key) = replay::mutation_key(
                &tables.relations,
                scope,
                tables.namespace.as_deref(),
                relation_key,
            )
            // A bare DROP may have skipped the only known off-path peer.
            .filter(|key| {
                *on_commit_only || relation_suffix_key(key) != key
                    || tables.contains_key(key.as_ref())
                    || tables.contains_key(&format!("{}.{key}", tables.namespace.as_deref().unwrap_or("public")))
            })
            .and_then(|key| {
                tables.note_guarded_drop(&key, *if_exists, true);
                replay::drop_table(&mut tables.relations, &key, *on_commit_only, *if_exists)
            }) {
                tables.retire_unresolved_add(&key, None);
            } else if !*on_commit_only {
                tables.unresolved_drop(relation_key, scope);
            }
        }
    }
}
