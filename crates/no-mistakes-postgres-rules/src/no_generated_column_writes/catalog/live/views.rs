use super::LiveTables;
use no_mistakes_postgres_engine::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::schema_state::{
    OpaqueTablePresence, SqlQualifiedName, SqlSchemaAuxiliaryEvent, SqlSchemaEvent,
    SqlSchemaEventKind, SqlSchemaTableMutation,
};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
mod baseline;
mod lookup;
pub(super) mod temp_deps;
pub(in super::super) use baseline::reconstruct_initial_views;
use lookup::{merge_possible_view, remove_view, ViewRemoval};
use temp_deps::apply_create_view;

pub(in super::super) fn is_view_event(event: &SqlSchemaEvent) -> bool {
    matches!(
        &event.kind,
        SqlSchemaEventKind::DiscardSession | SqlSchemaEventKind::DiscardTemp { conditional: false }
    ) || matches!(
        &event.kind,
        SqlSchemaEventKind::Auxiliary(aux)
            if matches!(
                &**aux,
                SqlSchemaAuxiliaryEvent::CreateView(view) if !view.conditional
            ) || matches!(
                &**aux,
                SqlSchemaAuxiliaryEvent::DropView { conditional: false, .. }
                    | SqlSchemaAuxiliaryEvent::RenameView { conditional: false, .. }
                    | SqlSchemaAuxiliaryEvent::SetViewSchema { conditional: false, .. }
            )
    )
}

pub(in super::super) fn history_event(event: &SqlSchemaEvent) -> bool {
    is_view_event(event)
        || matches!(
            event.kind,
            SqlSchemaEventKind::Opaque {
                table_presence: OpaqueTablePresence::RenameSchema(..),
                ..
            } | SqlSchemaEventKind::AlterTable {
                mutation: SqlSchemaTableMutation::RenameTable { .. }
                    | SqlSchemaTableMutation::RenameColumn { .. },
                ..
            }
        )
}

pub(in super::super::super) fn has_view_events(file: &SqlSchemaFileFacts) -> bool {
    file.schema_events.iter().any(history_event)
}

pub(in super::super::super) fn count_preceding(
    file: &SqlSchemaFileFacts,
    line: usize,
    column: usize,
) -> usize {
    file.schema_events
        .iter()
        .filter(|event| history_event(event) && event.precedes_write(line, column))
        .count()
}

pub(in super::super) fn view_identity(
    name: &SqlQualifiedName,
    scope: Option<&SqlCreationNamespace>,
    declared: Option<&str>,
) -> String {
    let bare = relation_part_key(&name.name);
    if let Some(schema) = &name.schema {
        return format!("{}.{bare}", relation_part_key(schema));
    }
    scope
        .and_then(|space| space.schema(declared))
        .map_or(bare.clone(), |schema| format!("{schema}.{bare}"))
}

pub(super) fn apply_event<'a>(
    tables: &mut LiveTables<'a>,
    file: &SqlSchemaFileFacts,
    event: &'a SqlSchemaEvent,
    temp_active: &mut bool,
) {
    if matches!(
        event.kind,
        SqlSchemaEventKind::DiscardSession | SqlSchemaEventKind::DiscardTemp { conditional: false }
    ) {
        tables.occupied_views.retain(|k| !k.starts_with("pg_temp."));
        tables.relations.retain(|k, _| !k.starts_with("pg_temp."));
        return;
    }
    let SqlSchemaEventKind::Auxiliary(aux) = &event.kind else {
        if let SqlSchemaEventKind::Opaque {
            table_presence: OpaqueTablePresence::RenameSchema(old, new),
            ..
        } = &event.kind
        {
            super::rename::schema(tables, old, new);
            return;
        }
        super::rename::column(tables, file, event);
        return;
    };
    let scope = event
        .search_path
        .as_ref()
        .or_else(|| file.search_path_before(event.execution_position()));
    match &**aux {
        SqlSchemaAuxiliaryEvent::CreateView(view) if !view.conditional => {
            apply_create_view(tables, view, scope, temp_active);
        }
        SqlSchemaAuxiliaryEvent::DropView {
            name,
            conditional: false,
            ..
        } => {
            remove_view(tables, scope, name);
        }
        SqlSchemaAuxiliaryEvent::RenameView {
            name,
            new,
            if_exists,
            conditional: false,
            ..
        } => {
            apply_rename_view(tables, scope, name, new, *if_exists);
        }
        SqlSchemaAuxiliaryEvent::SetViewSchema {
            name,
            schema,
            if_exists,
            conditional: false,
            ..
        } => {
            apply_set_view_schema(tables, scope, name, schema, *if_exists);
        }
        _ => {}
    }
}

fn apply_rename_view(
    tables: &mut LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    name: &SqlQualifiedName,
    new: &str,
    if_exists: bool,
) {
    let Some(removal) = remove_view(tables, scope, name) else {
        return;
    };
    let next_bare = relation_part_key(new);
    match removal {
        ViewRemoval::Definite(old) => {
            let suffix = relation_suffix_key(&old);
            let next = if suffix != old {
                format!("{}{next_bare}", &old[..old.len() - suffix.len()])
            } else {
                next_bare
            };
            tables.occupied_views.insert(next);
        }
        ViewRemoval::Possible { matched, exhausted } => {
            if exhausted && !if_exists && matched.len() == 1 {
                tables
                    .occupied_views
                    .insert(format!("{}.{next_bare}", matched[0]));
            } else {
                merge_possible_view(tables, &next_bare, &matched);
            }
        }
    }
}

fn apply_set_view_schema(
    tables: &mut LiveTables<'_>,
    scope: Option<&SqlCreationNamespace>,
    name: &SqlQualifiedName,
    schema: &str,
    if_exists: bool,
) {
    let Some(removal) = remove_view(tables, scope, name) else {
        return;
    };
    let dest = relation_part_key(schema);
    match removal {
        ViewRemoval::Definite(old) => {
            let suffix = relation_suffix_key(&old);
            tables.occupied_views.insert(format!("{dest}.{suffix}"));
        }
        ViewRemoval::Possible { exhausted, .. } => {
            let bare = relation_part_key(&name.name);
            if exhausted && !if_exists {
                tables.occupied_views.insert(format!("{dest}.{bare}"));
            } else {
                merge_possible_view(tables, &bare, &[dest]);
            }
        }
    }
}
