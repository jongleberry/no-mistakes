use super::super::{alter, auxiliary, dependencies, resolve};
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
        if cascade && (!if_exists || !state.opaque_statements.is_empty()) {
            resolve::apply_opaque(
                state,
                None,
                &SchemaCoverageCategory::ALL,
                "DROP TABLE CASCADE on unknown target",
                provenance,
            );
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
    let sequences = remove_dropped_tables(state, descendants.dropped.clone());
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
        auxiliary::drop_relation_dependents(state, &roots, provenance);
        for rel in state.relations.values_mut() {
            rel.foreign_keys.retain(|_, fk| {
                !descendants
                    .dropped
                    .iter()
                    .any(|(ds, dt)| ds == &fk.referenced_schema && dt == &fk.referenced_table)
            });
        }
    }
}

fn owned_index_keys(
    relation: &crate::schema_state::SchemaRelation,
) -> impl Iterator<Item = (String, String)> + '_ {
    relation
        .indexes
        .keys()
        .chain(relation.unique_constraints.keys())
        .chain(relation.primary_key.iter().map(|primary| &primary.name))
        .map(|name| (relation.schema.clone(), name.clone()))
}

fn remove_dropped_tables(
    state: &mut SchemaState,
    dropped: Vec<(String, String)>,
) -> Vec<(String, String)> {
    for rel_key in &dropped {
        state.relations.remove(rel_key);
    }
    dependencies::remove_owned_sequences(state, &dropped)
}
