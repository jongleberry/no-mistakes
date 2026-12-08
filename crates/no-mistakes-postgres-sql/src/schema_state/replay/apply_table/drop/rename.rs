use super::markers::{invalidate_candidate_name, invalidate_dropped_name, is_proven_absent};
use crate::schema_state::{SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName};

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

pub(in crate::schema_state::replay) fn mark_unmodeled_temp_rename(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    resolved_schema: Option<&str>,
) {
    if table.schema.as_deref() == Some("pg_temp")
        || resolved_schema == Some("pg_temp")
        || (table.schema.is_none()
            && state
                .relations
                .contains_key(&("pg_temp".to_string(), table.name.clone())))
    {
        state.has_unmodeled_temp_tables = true;
    }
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
    let unambiguous = qualified || rename_target_is_unambiguous(state, &old.0, &old.1);
    if old.0 != "pg_temp" && old != new && is_table && unambiguous {
        state.dropped_tables.insert(old.clone(), provenance.clone());
    }
    state.dropped_tables.remove(new);
    if !unambiguous {
        invalidate_candidate_name(state, &new.1);
    }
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
    mark_unmodeled_temp_rename(state, table, None);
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

pub(in crate::schema_state::replay) fn handle_opaque_rename(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    key: Option<&(String, String)>,
    if_exists: bool,
    new_name: &str,
) {
    if if_exists && key.is_none() && is_proven_absent(state, table) {
        return;
    }
    mark_unmodeled_temp_rename(state, table, key.map(|(schema, _)| schema.as_str()));
    let exact_schema = table.schema.as_deref().or_else(|| {
        key.and_then(|(schema, name)| {
            rename_target_is_unambiguous(state, schema, name).then_some(schema.as_str())
        })
    });
    if let Some(schema) = exact_schema {
        invalidate_dropped_name(state, Some(schema), new_name);
    } else {
        invalidate_candidate_name(state, new_name);
    }
}
