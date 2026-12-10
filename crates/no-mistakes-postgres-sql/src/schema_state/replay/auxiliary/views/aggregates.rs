use crate::schema_state::{SchemaState, SqlSchemaFunctionRef};

pub(super) fn catalog_is_first(state: &SchemaState) -> bool {
    // PostgreSQL searches its catalog implicitly first unless it appears in
    // search_path, and never searches the temporary schema for routines.
    state
        .search_path
        .iter()
        .position(|schema| schema == "pg_catalog")
        .is_none_or(|position| {
            state.search_path[..position]
                .iter()
                .all(|schema| schema == "pg_temp")
        })
}

fn is_unqualified_count(call: &SqlSchemaFunctionRef) -> bool {
    call.name.schema.is_none()
        && call.name.name == "count"
        && call.argument_types.as_deref() == Some(&[])
}

pub(super) fn remaining_calls<'a>(
    state: &SchemaState,
    calls: &'a [SqlSchemaFunctionRef],
    known_path: bool,
) -> impl Iterator<Item = &'a SqlSchemaFunctionRef> + Clone {
    // Retain the authored call spelling so replay and pg_get_viewdef agree.
    let catalog_count = known_path && catalog_is_first(state);
    calls
        .iter()
        .filter(move |call| !(catalog_count && is_unqualified_count(call)))
}
