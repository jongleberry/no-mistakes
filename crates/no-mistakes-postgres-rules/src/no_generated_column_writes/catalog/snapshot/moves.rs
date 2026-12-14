use super::{relation_part_key, relation_suffix_key, LiveTables, SqlSchemaFileFacts};
use crate::codebase::postgres::SqlTableSchemaEvent;

// A supplement describes the end of the migrations. Restore source identities
// before rewinding column lifetimes, including a later guarded recreation.
pub(super) fn rewind(tables: &mut LiveTables<'_>, schema: &[&SqlSchemaFileFacts]) {
    for file in super::super::live::ordered_schema(schema).into_iter().rev() {
        for event in file.table_events.iter().rev() {
            let SqlTableSchemaEvent::SetSchema { relation_key, schema, .. } = event else {
                continue;
            };
            let bare = relation_suffix_key(relation_key);
            let source = if relation_key == bare {
                let scope = event.search_path().or_else(|| file.search_path_before(event.position()));
                let Some(owner) = scope.and_then(|path| path.schema(tables.namespace.as_deref())) else {
                    continue;
                };
                format!("{owner}.{bare}")
            } else {
                relation_key.clone()
            };
            let destination = format!("{}.{bare}", relation_part_key(schema));
            if let Some(table) = tables.relations.remove(&destination) {
                tables.relations.insert(source, table);
            }
        }
    }
}
