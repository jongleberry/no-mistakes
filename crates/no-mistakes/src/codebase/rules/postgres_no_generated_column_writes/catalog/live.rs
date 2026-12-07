use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

mod ops;
use ops::{add, create, drop_columns, existing_key};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

#[derive(Clone)]
pub(crate) struct LiveColumn<'a> {
    pub(super) name: &'a str,
    pub(super) generated: bool,
    pub(super) generated_after_guard: Option<bool>,
    pub(super) generated_sources: Cow<'a, [String]>,
}

#[derive(Clone)]
pub(crate) struct LiveTable<'a> {
    pub(super) name: &'a str,
    pub(super) columns: Vec<LiveColumn<'a>>,
    pub(super) complete: bool,
    pub(super) ordered: bool,
    pub(super) catalog_order: Option<Arc<BTreeMap<&'a str, usize>>>,
    pub(super) unreplayed_drops: BTreeSet<String>,
    pub(super) temporary: bool,
    pub(super) can_qualify: bool,
}

pub(crate) type LiveTables<'a> = BTreeMap<String, LiveTable<'a>>;

impl LiveTable<'_> {
    pub(crate) fn is_complete(&self) -> bool {
        self.complete && self.guards_applied() && self.unreplayed_drops.is_empty()
    }

    pub(super) fn has_known_order(&self) -> bool {
        self.ordered && self.guards_applied() && self.unreplayed_drops.is_empty()
    }

    pub(super) fn guards_applied(&self) -> bool {
        self.columns
            .iter()
            .all(|column| column.generated_after_guard.is_none())
    }
}

pub(crate) fn live_tables<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    baseline: &LiveTables<'a>,
) -> LiveTables<'a> {
    replay(schema, None, baseline.clone())
}

/// Catalog state when `line` of `path` executes: earlier files plus that file's
/// earlier statements. Used for migration writes that precede later DDL.
pub(crate) fn tables_before<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    path: &Path,
    line: usize,
    column: usize,
    baseline: &LiveTables<'a>,
) -> LiveTables<'a> {
    replay(schema, Some((path, line, column)), baseline.clone())
}

fn replay<'a>(
    schema: &[&'a SqlSchemaFileFacts],
    cutoff: Option<(&Path, usize, usize)>,
    mut tables: LiveTables<'a>,
) -> LiveTables<'a> {
    for file in ordered_schema(schema) {
        let target = cutoff.filter(|(path, _, _)| file.path == *path);
        apply_file(
            &mut tables,
            file,
            target.map(|(_, line, column)| (line, column)),
        );
        if target.is_some() {
            break;
        }
    }
    tables
}

pub(super) fn ordered_schema<'a>(schema: &[&'a SqlSchemaFileFacts]) -> Vec<&'a SqlSchemaFileFacts> {
    let mut ordered = schema.to_vec();
    ordered.sort_by(|left, right| {
        crate::codebase::postgres::cmp_sql_rel(
            &left.path.to_string_lossy().replace('\\', "/"),
            &right.path.to_string_lossy().replace('\\', "/"),
        )
    });
    ordered
}

fn apply_file<'a>(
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
                false,
                false,
                true,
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
        apply_event(tables, event);
    }
}

fn apply_event<'a>(tables: &mut LiveTables<'a>, event: &'a SqlTableSchemaEvent) {
    match event {
        SqlTableSchemaEvent::Create {
            relation_key,
            unqualified_table,
            columns,
            temporary,
            if_not_exists,
            columns_complete,
            ..
        } => create(
            tables,
            relation_key,
            unqualified_table,
            columns,
            *if_not_exists,
            *temporary,
            *columns_complete,
        ),
        SqlTableSchemaEvent::AddColumn {
            relation_key,
            unqualified_table,
            column,
            if_not_exists,
            table_if_exists,
            ..
        } => add(
            tables,
            relation_key,
            unqualified_table,
            column.into(),
            *if_not_exists,
            *table_if_exists,
        ),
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
