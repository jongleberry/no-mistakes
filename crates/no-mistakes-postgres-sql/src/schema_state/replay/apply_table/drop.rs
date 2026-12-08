use super::super::{alter, auxiliary, dependencies, resolve};
use super::owned_index_keys;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn drop_table(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    if_exists: bool,
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    let Some(key) = resolve::relation_key(state, table) else {
        let dropped_schema = match table.schema.as_deref() {
            Some("pg_temp") => None,
            Some(schema) => Some(schema),
            None => unambiguous_persistent_schema(state),
        };
        if let Some(schema) = dropped_schema {
            state
                .dropped_tables
                .insert((schema.to_string(), table.name.clone()), provenance.clone());
        }
        if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
            resolve::apply_opaque(
                state,
                None,
                &SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
            auxiliary::invalidate_view_candidates(state, table, provenance);
        }
        return;
    };
    drop_resolved_key(state, key, cascade, provenance);
}

pub(in crate::schema_state::replay) fn drop_resolved_key(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    if let Some(parent) = state.relations[&key].partition_of.clone() {
        alter::partition::retain_incomplete_parent_coverage(state, &parent, provenance);
    }
    let descendants = resolve::drop_descendant_closure(state, key, cascade);
    let indexes: Vec<_> = if cascade {
        descendants
            .dropped
            .iter()
            .flat_map(|key| owned_index_keys(&state.relations[key]))
            .collect()
    } else {
        Vec::new()
    };
    let sequences = remove_dropped_tables(state, descendants.dropped.clone(), provenance);
    for (us, ut) in descendants.uncertain {
        let target = SqlQualifiedName {
            schema: Some(us),
            name: ut,
        };
        resolve::apply_opaque(
            state,
            Some(&target),
            &SchemaCoverageCategory::ALL,
            "DROP TABLE parent cannot prove survival of child with unknown partition status",
            provenance,
        );
    }
    if cascade {
        let roots: Vec<_> = descendants
            .dropped
            .iter()
            .cloned()
            .chain(sequences)
            .chain(indexes)
            .collect();
        auxiliary::cascade_relation_dependents(state, &roots, provenance);
        for rel in state.relations.values_mut() {
            rel.foreign_keys.retain(|_, fk| {
                !descendants
                    .dropped
                    .iter()
                    .any(|(ds, dt)| ds == &fk.referenced_schema && dt == &fk.referenced_table)
            });
        }
    } else {
        let dropped: std::collections::BTreeSet<_> = descendants.dropped.iter().collect();
        for rel in state.relations.values_mut() {
            rel.triggers.retain(|_, trigger| {
                trigger
                    .referenced_table
                    .as_ref()
                    .is_none_or(|key| !dropped.contains(key))
            });
        }
    }
}

fn remove_dropped_tables(
    state: &mut SchemaState,
    dropped: Vec<(String, String)>,
    provenance: &SchemaProvenance,
) -> Vec<(String, String)> {
    for rel_key in &dropped {
        state.relations.remove(rel_key);
        if rel_key.0 != "pg_temp" {
            state
                .dropped_tables
                .insert(rel_key.clone(), provenance.clone());
        }
    }
    dependencies::remove_owned_sequences(state, &dropped)
}

fn unambiguous_persistent_schema(state: &SchemaState) -> Option<&str> {
    if state.search_path.iter().any(|schema| schema == "$user") {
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

pub(in crate::schema_state::replay) fn record_rename(
    state: &mut SchemaState,
    old: &(String, String),
    new: &(String, String),
    kind: crate::schema_state::SchemaRelationKind,
    provenance: &SchemaProvenance,
) {
    let is_table = matches!(
        kind,
        crate::schema_state::SchemaRelationKind::Table
            | crate::schema_state::SchemaRelationKind::PartitionedTable
    );
    if old.0 != "pg_temp" && old != new && is_table {
        state.dropped_tables.insert(old.clone(), provenance.clone());
    }
    state.dropped_tables.remove(new);
}

pub(in crate::schema_state::replay) fn record_unresolved_rename(
    state: &mut SchemaState,
    table: &SqlQualifiedName,
    new: &str,
    provenance: &SchemaProvenance,
) {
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

#[cfg(test)]
mod tests;
