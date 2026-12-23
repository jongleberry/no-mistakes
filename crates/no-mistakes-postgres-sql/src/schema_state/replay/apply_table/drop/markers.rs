use crate::schema_state::{OpaqueTablePresence, SchemaState, SqlQualifiedName};

pub(super) fn table_roots_are_proven(state: &SchemaState, keys: &[(String, String)]) -> bool {
    keys.iter().all(|key| {
        let relation = &state.relations[key];
        relation.view.is_none()
            && !state.possibly_removed_tables.contains(key)
            && !relation.may_be_absent()
    })
}

pub(super) fn unambiguous_persistent_schema<'a>(
    state: &'a SchemaState,
    table_name: &str,
) -> Option<&'a str> {
    if state.has_unmodeled_temp_tables
        || state.unmodeled_temp_names.contains_key(table_name)
        || state.search_path.iter().any(|schema| schema == "$user")
    {
        return None;
    }
    let mut schemas = state
        .search_path
        .iter()
        .map(String::as_str)
        .filter(|schema| !matches!(*schema, "pg_catalog" | "pg_temp"));
    let first = schemas.next()?;
    schemas.next().is_none().then_some(first)
}

pub(in crate::schema_state::replay) fn invalidate_dropped_name(
    state: &mut SchemaState,
    schema: Option<&str>,
    name: &str,
) {
    if let Some(schema) = schema {
        state
            .dropped_tables
            .remove(&(schema.to_string(), name.to_string()));
    } else {
        state
            .dropped_tables
            .retain(|(_, dropped), _| dropped != name);
    }
}

pub(super) fn invalidate_candidate_name(state: &mut SchemaState, name: &str) {
    if state.search_path.iter().any(|schema| schema == "$user") {
        invalidate_dropped_name(state, None, name);
        return;
    }
    let mut had_candidate = false;
    for schema in &state.search_path {
        if !matches!(schema.as_str(), "pg_catalog" | "pg_temp") {
            had_candidate = true;
            state
                .dropped_tables
                .remove(&(schema.clone(), name.to_string()));
        }
    }
    if !had_candidate {
        state
            .dropped_tables
            .remove(&("public".to_string(), name.to_string()));
    }
}

pub(in crate::schema_state::replay) fn invalidate_opaque_presence(
    state: &mut SchemaState,
    presence: &OpaqueTablePresence,
    unknown_path: bool,
) {
    match presence {
        OpaqueTablePresence::None
        | OpaqueTablePresence::CreatedSequence
        | OpaqueTablePresence::DroppedSchemas(_)
        | OpaqueTablePresence::DroppedTable => {}
        OpaqueTablePresence::All => {
            state.has_unmodeled_temp_tables = true;
            state.dropped_tables.clear();
        }
        OpaqueTablePresence::TempTable(Some(name), expires) => {
            // A surviving alternative keeps the name live across commit.
            state
                .unmodeled_temp_names
                .entry(name.clone())
                .and_modify(|all_drop| *all_drop &= *expires)
                .or_insert(*expires);
        }
        OpaqueTablePresence::TempTable(None, _) => state.has_unmodeled_temp_tables = true,
        OpaqueTablePresence::RenameSchema(_, schema) => {
            state.dropped_tables.retain(|(s, _), _| s != schema);
        }
        OpaqueTablePresence::CreatedTable { table, .. } => {
            invalidate_created_table(state, table, unknown_path);
        }
    }
}

pub(in crate::schema_state::replay) fn invalidate_created_table(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    unknown_path: bool,
) {
    if let Some(schema) = table.schema.as_deref() {
        invalidate_dropped_name(state, Some(schema), &table.name);
    } else if unknown_path {
        invalidate_dropped_name(state, None, &table.name);
    } else {
        invalidate_candidate_name(state, &table.name);
    }
}

pub(in crate::schema_state::replay) fn is_proven_absent(
    state: &SchemaState,
    table: &SqlQualifiedName,
) -> bool {
    let schema = match table.schema.as_deref() {
        Some("pg_temp") => return false,
        Some(schema) => schema,
        None => match unambiguous_persistent_schema(state, &table.name) {
            Some(schema) => schema,
            None => return false,
        },
    };
    let key = (schema.to_string(), table.name.clone());
    !state.relations.contains_key(&key) && state.dropped_tables.contains_key(&key)
}
