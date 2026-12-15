use super::{relation_suffix_key, MigrationChanges, SqlSchemaFileFacts};
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeSet, VecDeque};

type Renames<'a> = VecDeque<(usize, &'a SqlSchemaFileFacts, &'a SqlSchemaEvent)>;

pub(super) fn collect<'a>(files: &[&'a SqlSchemaFileFacts]) -> Renames<'a> {
    let mut result = VecDeque::new();
    let mut offset = 0;
    for &file in files {
        for event in &file.schema_events {
            if matches!(
                event.kind,
                SqlSchemaEventKind::AlterTable {
                    mutation: SqlSchemaTableMutation::RenameColumn { .. },
                    ..
                }
            ) {
                let before = file.table_events.partition_point(|item| {
                    (item.source_order(), item.execution_position())
                        < (event.source_order.as_slice(), event.execution_position())
                });
                result.push_back((offset + before, file, event));
            }
        }
        offset += file.table_events.len();
    }
    result
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn renames(
        &mut self,
        events: &mut Renames<'a>,
        ordinal: usize,
        namespace: Option<&str>,
        visible: &BTreeSet<String>,
        temporary: &BTreeSet<&str>,
    ) {
        while let Some((at, file, event)) = events.pop_front_if(|item| item.0 <= ordinal) {
            let SqlSchemaEventKind::AlterTable {
                table,
                mutation: SqlSchemaTableMutation::RenameColumn { old, new },
                ..
            } = &event.kind
            else {
                continue;
            };
            let name = super::super::super::live::views::view_identity(table, None, None);
            let scope = event
                .search_path
                .as_ref()
                .or_else(|| file.search_path_before(event.execution_position()));
            if table.schema.is_none()
                && !matches!(scope, Some(SqlCreationNamespace::Ordered(_)))
                && temporary.contains(name.as_str())
            {
                continue;
            }
            let Some(key) = SqlCreationNamespace::mutation_key(scope, &name, namespace, |key| {
                key.strip_prefix("pg_temp.")
                    .map_or_else(|| visible.contains(key), |bare| temporary.contains(bare))
            }) else {
                continue;
            };
            if !key.starts_with("pg_temp.") && visible.contains(key.as_ref()) {
                self.exact
                    .entry(key.into_owned())
                    .or_default()
                    .renames
                    .push((at, old, new));
            }
        }
    }
}

impl MigrationChanges<'_> {
    pub(super) fn was_dropped(&self, key: &str, namespace: Option<&str>) -> bool {
        let dropped = |key| self.exact.get(key).is_some_and(|table| table.table_dropped);
        dropped(key)
            || namespace.is_some_and(|ns| {
                let bare = relation_suffix_key(key);
                bare != key && key == format!("{ns}.{bare}") && dropped(bare)
            })
    }
}
