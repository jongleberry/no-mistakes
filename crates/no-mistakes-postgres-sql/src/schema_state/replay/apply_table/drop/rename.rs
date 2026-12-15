use super::markers::{invalidate_candidate_name, invalidate_dropped_name, is_proven_absent};
use crate::schema_state::{SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName};

enum RenameCandidates {
    Unambiguous,
    Schemas(Vec<String>),
    Any,
}

fn rename_candidates(
    state: &SchemaState,
    target_schema: &str,
    target_name: &str,
) -> RenameCandidates {
    let mut candidates = Vec::new();
    let mut ambiguous = false;
    for schema in super::super::super::resolve::effective_search_path(state) {
        if schema == "pg_catalog" {
            continue;
        }
        if schema == target_schema {
            if target_schema != "pg_temp" {
                candidates.push(schema);
            }
            return if ambiguous {
                RenameCandidates::Schemas(candidates)
            } else {
                RenameCandidates::Unambiguous
            };
        }
        if schema == "$user" {
            return RenameCandidates::Any;
        }
        if schema == "pg_temp" {
            let key = (schema, target_name.to_string());
            if state.has_unmodeled_temp_tables
                || state.unmodeled_temp_names.contains_key(target_name)
                || state.relations.contains_key(&key)
                || state.sequences.contains_key(&key)
            {
                ambiguous = true;
            }
            continue;
        }
        let key = (schema.clone(), target_name.to_string());
        if state.relations.contains_key(&key)
            || state.sequences.contains_key(&key)
            || !state.dropped_tables.contains_key(&key)
        {
            ambiguous = true;
            candidates.push(schema);
        }
    }
    if target_schema != "pg_temp" {
        candidates.push(target_schema.to_string());
    }
    RenameCandidates::Schemas(candidates)
}

fn invalidate_rename_destinations(
    state: &mut SchemaState,
    candidates: RenameCandidates,
    dest_schema: &str,
    dest_name: &str,
) {
    match candidates {
        RenameCandidates::Unambiguous => {
            invalidate_dropped_name(state, Some(dest_schema), dest_name);
        }
        RenameCandidates::Schemas(schemas) => {
            for schema in schemas {
                invalidate_dropped_name(state, Some(&schema), dest_name);
            }
        }
        RenameCandidates::Any => {
            invalidate_dropped_name(state, None, dest_name);
        }
    }
}

pub(in crate::schema_state::replay) fn mark_unmodeled_temp_rename(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    resolved_schema: Option<&str>,
) {
    if table.schema.as_deref() == Some("pg_temp")
        || resolved_schema == Some("pg_temp")
        || (table.schema.is_none()
            && resolved_schema.is_none()
            && (state
                .relations
                .contains_key(&("pg_temp".to_string(), table.name.clone()))
                || state.unmodeled_temp_names.contains_key(&table.name)))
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
    ) || (kind == SchemaRelationKind::ForeignTable && old.0 != new.0);
    let candidates = if qualified {
        RenameCandidates::Unambiguous
    } else {
        rename_candidates(state, &old.0, &old.1)
    };
    state.retarget_opaque_statements(old, new);
    if old.0 != "pg_temp"
        && old != new
        && is_table
        && matches!(candidates, RenameCandidates::Unambiguous)
    {
        state.dropped_tables.insert(old.clone(), provenance.clone());
    }
    if old.0 == new.0 {
        invalidate_rename_destinations(state, candidates, &new.0, &new.1);
    } else {
        invalidate_dropped_name(state, Some(&new.0), &new.1);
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
    if let Some(schema) = table.schema.as_deref() {
        mark_unmodeled_temp_rename(state, table, Some(schema));
        invalidate_dropped_name(state, Some(schema), new_name);
    } else if let Some((schema, name)) = key {
        let candidates = rename_candidates(state, schema, name);
        mark_unmodeled_temp_rename(state, table, Some(schema));
        invalidate_rename_destinations(state, candidates, schema, new_name);
    } else {
        mark_unmodeled_temp_rename(state, table, None);
        invalidate_candidate_name(state, new_name);
    }
}
