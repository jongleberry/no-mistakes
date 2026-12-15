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
) {
    let SqlSchemaEventKind::AlterTable {
        table, mutation, ..
    } = &event.kind
    else {
        return;
    };
    let scope = event
        .search_path
        .as_ref()
        .or_else(|| file.search_path_before(event.execution_position()));
    let name = super::views::view_identity(table, None, None);
    let target = no_mistakes_postgres_sql::types::SqlCreationNamespace::mutation_key(
        scope,
        &name,
        tables.namespace.as_deref(),
        |candidate| tables.contains_key(candidate) || tables.occupied_views.contains(candidate),
    );
    if target.is_some_and(|key| tables.occupied_views.contains(key.as_ref())) {
        return;
    }
    let Some(key) =
        replay::mutation_key(&tables.relations, scope, tables.namespace.as_deref(), &name)
    else {
        return;
    };
    if let SqlSchemaTableMutation::RenameTable { new } = mutation {
        if key.starts_with("pg_temp.") {
            let dest = format!(
                "pg_temp.{}",
                no_mistakes_postgres_sql::idents::relation_part_key(new)
            );
            if let Some(mut entry) = tables.relations.remove(key.as_ref()) {
                entry.name = new;
                tables.relations.insert(dest, entry);
            }
        }
        return;
    }
    let SqlSchemaTableMutation::RenameColumn { old, new } = mutation else {
        return;
    };
    if let Some(entry) = tables.get_mut(key.as_ref()) {
        rename(entry, old, new);
    }
}

pub(in super::super) fn rename<'a>(entry: &mut super::LiveTable<'a>, from: &str, to: &'a str) {
    if !entry.columns.iter().any(|column| column.name == from) {
        return;
    }
    for column in &mut entry.columns {
        if column.name == from {
            column.name = to;
        }
        if column.generated_sources.iter().any(|name| name == from) {
            for source in column.generated_sources.to_mut() {
                if source == from {
                    to.clone_into(source);
                }
            }
            column.generated_sources.to_mut().sort_unstable();
        }
    }
    if let Some(order) = &mut entry.catalog_order {
        let order = Arc::make_mut(order);
        if let Some(index) = order.remove(from) {
            order.insert(to, index);
        }
    }
}
