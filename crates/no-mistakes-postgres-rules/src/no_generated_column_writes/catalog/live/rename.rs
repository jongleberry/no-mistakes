use super::{replay, LiveTables};
use no_mistakes_postgres_engine::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use std::sync::Arc;

pub(in super::super) fn column<'a>(
    tables: &mut LiveTables<'a>,
    file: &SqlSchemaFileFacts,
    event: &'a SqlSchemaEvent,
    rewind: bool,
) {
    let SqlSchemaEventKind::AlterTable {
        table,
        mutation: SqlSchemaTableMutation::RenameColumn { old, new },
        ..
    } = &event.kind
    else {
        return;
    };
    let scope = event
        .search_path
        .as_ref()
        .or_else(|| file.search_path_before(event.execution_position()));
    let name = super::views::view_identity(table, None, None);
    let Some(key) =
        replay::mutation_key(&tables.relations, scope, tables.namespace.as_deref(), &name)
    else {
        return;
    };
    let Some(entry) = tables.get_mut(key.as_ref()) else {
        return;
    };
    let (from, to) = if rewind { (new, old) } else { (old, new) };
    if !entry.columns.iter().any(|column| column.name == from) {
        return;
    }
    // Reusing the old name after a rename creates a different lifetime.
    if rewind {
        entry.columns.retain(|column| column.name != to);
    }
    for column in &mut entry.columns {
        if column.name == from {
            column.name = to;
        }
        if column.generated_sources.contains(from) {
            for source in column.generated_sources.to_mut() {
                if source == from {
                    source.clone_from(to);
                }
            }
        }
    }
    if let Some(order) = &mut entry.catalog_order {
        let order = Arc::make_mut(order);
        if let Some(index) = order.remove(from.as_str()) {
            order.insert(to, index);
        }
    }
}
