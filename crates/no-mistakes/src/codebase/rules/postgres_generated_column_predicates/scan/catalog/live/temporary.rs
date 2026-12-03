use super::super::{column_index, tracked_columns, ColumnIndex, LiveColumns, LiveTable, Tracked};
use super::{apply_event, LiveEntry};
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use crate::codebase::rules::postgres_generated_column_predicates::CompiledOptions;
use std::collections::BTreeMap;

pub(in super::super::super) struct Snapshot {
    pub position: (usize, usize),
    pub tracked: Vec<Tracked>,
    pub columns: ColumnIndex,
}

pub(in super::super::super) fn temporary_timeline(
    file: &SqlSchemaFileFacts,
    opts: &CompiledOptions,
) -> Vec<Snapshot> {
    if !file.table_events.iter().any(|event| {
        matches!(
            event,
            SqlTableSchemaEvent::Create {
                temporary: true,
                ..
            }
        )
    }) {
        return Vec::new();
    }
    let mut tables: BTreeMap<String, LiveEntry> = BTreeMap::new();
    let mut timeline = Vec::new();
    for event in &file.table_events {
        let target = match event {
            SqlTableSchemaEvent::Create {
                temporary: true, ..
            } => None,
            SqlTableSchemaEvent::Create { .. } => continue,
            SqlTableSchemaEvent::AddColumn {
                relation_key,
                unqualified_table,
                ..
            }
            | SqlTableSchemaEvent::DropColumn {
                relation_key,
                unqualified_table,
                ..
            }
            | SqlTableSchemaEvent::Drop {
                relation_key,
                unqualified_table,
                ..
            } => Some((relation_key, unqualified_table)),
        };
        if let Some((key, unqualified)) = target {
            let keys: Vec<_> = tables.keys().map(String::as_str).collect();
            let resolved = crate::codebase::postgres::idents::resolve_live_relation_key(
                &keys,
                |base| tables.get(base).is_some_and(|entry| entry.can_qualify),
                key,
                unqualified,
            );
            if !resolved.is_some_and(|key| tables.contains_key(&key)) {
                continue;
            }
        }
        apply_event(&mut tables, event);
        let temp: LiveColumns = tables
            .iter()
            .map(|(key, entry)| {
                (
                    key.clone(),
                    LiveTable {
                        display: entry.display.clone(),
                        columns: entry.columns.clone(),
                        created_unqualified: true,
                    },
                )
            })
            .collect();
        let columns = column_index(&temp);
        let tracked = tracked_columns(&temp, opts);
        let position = match event {
            SqlTableSchemaEvent::Create {
                line,
                position_column,
                ..
            }
            | SqlTableSchemaEvent::AddColumn {
                line,
                position_column,
                ..
            }
            | SqlTableSchemaEvent::DropColumn {
                line,
                position_column,
                ..
            }
            | SqlTableSchemaEvent::Drop {
                line,
                position_column,
                ..
            } => (*line, *position_column),
        };
        timeline.push(Snapshot {
            position,
            tracked,
            columns,
        });
    }
    timeline.sort_by_key(|snapshot| snapshot.position);
    timeline
}

pub(in super::super::super) fn active_catalog<'a>(
    timeline: &'a [Snapshot],
    use_: &crate::codebase::postgres::statements::SqlColumnUseFact,
) -> Option<(&'a [Tracked], &'a ColumnIndex)> {
    let count =
        timeline.partition_point(|snapshot| snapshot.position < (use_.line, use_.position_column));
    count
        .checked_sub(1)
        .map(|index| (timeline[index].tracked.as_slice(), &timeline[index].columns))
}
