use super::{resolve, scope, Kind, SchemaProvenance, SchemaState};
use crate::schema_state::{SqlQualifiedName, SqlSchemaCreateIndex};

pub(super) fn temporary_may_shadow(
    state: &SchemaState,
    table: &SqlQualifiedName,
    resolved_schema: &str,
) -> bool {
    table.schema.is_none()
        && super::super::possible_tables::may_have_untracked_binding(state, "pg_temp", &table.name)
        && resolve::effective_search_path(state)
            .iter()
            .take_while(|schema| schema.as_str() != resolved_schema)
            .any(|schema| schema == "pg_temp")
}

pub(in crate::schema_state::replay) fn unresolved_column_target(
    state: &mut SchemaState,
    event: &Kind,
    provenance: &SchemaProvenance,
) -> bool {
    let Kind::AddColumn {
        table,
        table_if_exists,
        catalog_guard: true,
        ..
    } = event
    else {
        return false;
    };
    if resolve::relation_key(state, table).is_some() {
        return false;
    }
    if !(*table_if_exists && super::super::apply_table::is_proven_absent(state, table)) {
        resolve::apply_scoped_opaque(
            state,
            table,
            &super::super::steps::affected_categories(event),
            "column existence guard target is unresolved",
            provenance,
        );
    }
    true
}

pub(in crate::schema_state::replay) fn record_unresolved_index(
    state: &mut SchemaState,
    index: &SqlSchemaCreateIndex,
    provenance: &SchemaProvenance,
) {
    if index.catalog_guard.is_some() {
        scope::mark_index_change(
            state,
            &index.table,
            index.only,
            "index existence guard target is unresolved",
            provenance,
        );
    }
}

pub(in crate::schema_state::replay) fn skip_opaque_table_creation(
    state: &SchemaState,
    presence: &crate::schema_state::OpaqueTablePresence,
    observed_path: Option<&crate::types::SqlCreationNamespace>,
) -> bool {
    use crate::{schema_state::OpaqueTablePresence, types::SqlCreationNamespace};
    let OpaqueTablePresence::CreatedTable {
        table,
        if_not_exists: true,
        ..
    } = presence
    else {
        return false;
    };
    let schema = table.schema.as_deref().or_else(|| match observed_path {
        Some(SqlCreationNamespace::Ordered(schemas)) => schemas.first().map(String::as_str),
        Some(path) => path.schema(None),
        None => state.search_path.first().map(String::as_str),
    });
    let schema = schema.filter(|schema| !matches!(*schema, "$user" | "pg_catalog" | "pg_temp"));
    schema.is_some_and(|schema| super::proven_occupied_name(state, schema, &table.name))
}
