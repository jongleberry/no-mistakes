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
) -> Vec<(String, String)> {
    let Some(key) = resolve::relation_key(state, table) else {
        let dropped_schema = match table.schema.as_deref() {
            Some("pg_temp") => None,
            Some(schema) => Some(schema),
            None => unambiguous_persistent_schema(state, &table.name),
        };
        if let Some(schema) = dropped_schema {
            state
                .dropped_tables
                .insert((schema.to_string(), table.name.clone()), provenance.clone());
        }
        let absent = match table.schema.as_deref() {
            Some(schema) => vec![(schema.to_string(), table.name.clone())],
            None => vec![(resolve::creation_schema(state, None), table.name.clone())],
        };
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
        return absent;
    };
    drop_resolved_key(state, key, cascade, provenance)
}

pub(in crate::schema_state::replay) fn drop_resolved_key(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    provenance: &SchemaProvenance,
) -> Vec<(String, String)> {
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
    descendants.dropped
}

fn remove_dropped_tables(
    state: &mut SchemaState,
    dropped: Vec<(String, String)>,
    provenance: &SchemaProvenance,
) -> Vec<(String, String)> {
    for rel_key in &dropped {
        let rel = state.relations.remove(rel_key).expect("dropped relation");
        state.index_owners.remove_owner(rel_key, rel.indexes.keys());
        if rel_key.0 != "pg_temp" {
            state
                .dropped_tables
                .insert(rel_key.clone(), provenance.clone());
        }
    }
    dependencies::remove_owned_sequences(state, &dropped)
}

mod markers;
mod rename;
use markers::unambiguous_persistent_schema;
pub(in crate::schema_state::replay) use markers::{
    invalidate_dropped_name, invalidate_opaque_presence, is_proven_absent,
};
pub(in crate::schema_state::replay) use rename::{
    handle_opaque_rename, mark_unmodeled_temp_rename, record_rename, record_unresolved_rename,
};

#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod tests;
