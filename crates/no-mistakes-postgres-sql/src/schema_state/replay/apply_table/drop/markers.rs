use crate::schema_state::{
    OpaqueTablePresence, SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName,
};

pub(super) fn unambiguous_persistent_schema(state: &SchemaState) -> Option<&str> {
    if state.has_unmodeled_temp_tables || state.search_path.iter().any(|schema| schema == "$user") {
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

pub(in crate::schema_state::replay) fn invalidate_opaque_presence(
    state: &mut SchemaState,
    presence: &OpaqueTablePresence,
    unknown_path: bool,
) {
    match presence {
        OpaqueTablePresence::None => {}
        OpaqueTablePresence::All => {
            state.has_unmodeled_temp_tables = true;
            state.dropped_tables.clear();
        }
        OpaqueTablePresence::TempTable => state.has_unmodeled_temp_tables = true,
        OpaqueTablePresence::Schema(schema) => {
            state.dropped_tables.retain(|(s, _), _| s != schema);
        }
        OpaqueTablePresence::CreatedTable(table) => {
            if let Some(schema) = table.schema.as_deref() {
                invalidate_dropped_name(state, Some(schema), &table.name);
            } else if unknown_path || state.search_path.iter().any(|schema| schema == "$user") {
                invalidate_dropped_name(state, None, &table.name);
            } else {
                let mut had_candidate = false;
                for schema in &state.search_path {
                    if !matches!(schema.as_str(), "pg_catalog" | "pg_temp") {
                        had_candidate = true;
                        state
                            .dropped_tables
                            .remove(&(schema.clone(), table.name.clone()));
                    }
                }
                if !had_candidate {
                    state
                        .dropped_tables
                        .remove(&("public".to_string(), table.name.clone()));
                }
            }
        }
    }
}

pub(in crate::schema_state::replay) fn is_proven_absent(
    state: &SchemaState,
    table: &SqlQualifiedName,
) -> bool {
    let schema = match table.schema.as_deref() {
        Some("pg_temp") => return false,
        Some(schema) => schema,
        None => match unambiguous_persistent_schema(state) {
            Some(schema) => schema,
            None => return false,
        },
    };
    let key = (schema.to_string(), table.name.clone());
    !state.relations.contains_key(&key) && state.dropped_tables.contains_key(&key)
}

fn rename_target_is_unambiguous(
    state: &SchemaState,
    target_schema: &str,
    target_name: &str,
) -> bool {
    if state.has_unmodeled_temp_tables {
        return false;
    }
    for schema in &state.search_path {
        if schema == "$user" {
            return false;
        }
        if matches!(schema.as_str(), "pg_catalog" | "pg_temp") {
            continue;
        }
        if schema == target_schema {
            return true;
        }
        let key = (schema.clone(), target_name.to_string());
        if state.relations.contains_key(&key)
            || state.sequences.contains_key(&key)
            || !state.dropped_tables.contains_key(&key)
        {
            return false;
        }
    }
    false
}

pub(in crate::schema_state::replay) fn record_rename(
    state: &mut SchemaState,
    old: &(String, String),
    new: &(String, String),
    kind: SchemaRelationKind,
    qualified: bool,
    provenance: &SchemaProvenance,
) {
    let is_table = matches!(
        kind,
        SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
    );
    if old.0 != "pg_temp"
        && old != new
        && is_table
        && (qualified || rename_target_is_unambiguous(state, &old.0, &old.1))
    {
        state.dropped_tables.insert(old.clone(), provenance.clone());
    }
    state.dropped_tables.remove(new);
}

pub(in crate::schema_state::replay) fn record_unresolved_rename(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    new: &str,
    provenance: &SchemaProvenance,
) {
    if if_exists && is_proven_absent(state, table) {
        return;
    }
    if let Some(schema) = table
        .schema
        .as_deref()
        .filter(|schema| *schema != "pg_temp")
    {
        if table.name != new {
            state
                .dropped_tables
                .insert((schema.to_string(), table.name.clone()), provenance.clone());
        }
    }
    invalidate_dropped_name(state, table.schema.as_deref(), new);
}
