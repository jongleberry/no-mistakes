use super::{resolve, scope, Kind, SchemaProvenance, SchemaState};
use crate::schema_state::SqlSchemaCreateIndex;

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
