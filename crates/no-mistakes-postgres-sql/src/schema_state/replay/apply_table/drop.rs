use super::super::{alter, auxiliary, dependencies, resolve};
use super::owned_index_keys;
use crate::schema_state::{
    SchemaCoverageCategory, SchemaProvenance, SchemaState, SqlQualifiedName,
};
use std::collections::BTreeSet;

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
            None => unambiguous_persistent_schema(state, &table.name),
        };
        if let Some(schema) = dropped_schema {
            state
                .dropped_tables
                .insert((schema.to_string(), table.name.clone()), provenance.clone());
        }
        if cascade && (!if_exists || state.has_relation_opacity()) {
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
    drop_resolved_keys(state, vec![key], cascade, &BTreeSet::new(), provenance);
}

pub(in crate::schema_state::replay) fn drop_resolved_keys(
    state: &mut SchemaState,
    keys: Vec<(String, String)>,
    cascade: bool,
    possible_replacements: &BTreeSet<(String, String)>,
    provenance: &SchemaProvenance,
) {
    if keys.is_empty() {
        return;
    }
    let parents = keys
        .iter()
        .filter_map(|key| state.relations[key].partition_of.clone())
        .collect::<Vec<_>>();
    alter::partition::retain_incomplete_parent_coverage(state, &parents, provenance);
    let descendants = resolve::drop_descendant_closure(state, keys, cascade);
    let indexes: Vec<_> = if cascade {
        descendants
            .dropped
            .iter()
            .flat_map(|key| owned_index_keys(&state.relations[key]))
            .collect()
    } else {
        Vec::new()
    };
    let mut dropped: BTreeSet<_> = descendants.dropped.iter().cloned().collect();
    let mut possible = possible_replacements.clone();
    let replacements =
        remove_replacements_of_dropped_parents(state, &dropped, cascade, &mut possible);
    dropped.extend(replacements);
    let sequences = remove_dropped_tables(state, &dropped, provenance);
    for key in descendants.uncertain {
        if dropped.contains(&key) {
            continue;
        }
        state
            .relations
            .get_mut(&key)
            .expect("known descendant")
            .possibly_absent = true;
        let (us, ut) = key;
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
        let roots: Vec<_> = dropped
            .iter()
            .filter(|key| !possible_replacements.contains(*key))
            .cloned()
            .chain(sequences)
            .chain(indexes)
            .collect();
        auxiliary::cascade_relation_dependents(state, &roots, provenance);
        dependencies::invalidate_possible_relation_dependencies(state, &possible, provenance);
        let possible: Vec<_> = possible.into_iter().collect();
        auxiliary::invalidate_possible_relation_removals(
            state,
            &possible,
            true,
            "a same-name replacement may preserve relation dependencies",
            provenance,
        );
    }
    for relation in state.relations.values_mut() {
        if cascade {
            relation.foreign_keys.retain(|_, fk| {
                !dropped.contains(&(fk.referenced_schema.clone(), fk.referenced_table.clone()))
            });
        } else {
            relation.triggers.retain(|_, trigger| {
                trigger
                    .referenced_table
                    .as_ref()
                    .is_none_or(|key| !dropped.contains(key))
            });
        }
    }
}

fn remove_replacements_of_dropped_parents(
    state: &mut SchemaState,
    dropped: &BTreeSet<(String, String)>,
    cascade: bool,
    partial: &mut BTreeSet<(String, String)>,
) -> Vec<(String, String)> {
    let mut exhausted = Vec::new();
    for (key, relation) in &mut state.relations {
        let before = relation.possible_replacements.len();
        relation.possible_replacements.retain(|replacement| {
            replacement
                .partition_of
                .as_ref()
                .is_none_or(|parent| !dropped.contains(parent))
                && (!cascade
                    || !replacement
                        .inherited_from
                        .iter()
                        .any(|parent| dropped.contains(parent)))
        });
        if relation.possible_replacements.len() != before {
            relation.refresh_replacement_parents();
            if relation.replacement_only && relation.possible_replacements.is_empty() {
                exhausted.push(key.clone());
            } else if !dropped.contains(key) {
                relation.possibly_absent = true;
                partial.insert(key.clone());
            }
        }
    }
    exhausted
}

fn remove_dropped_tables(
    state: &mut SchemaState,
    dropped: &BTreeSet<(String, String)>,
    provenance: &SchemaProvenance,
) -> Vec<(String, String)> {
    for rel_key in dropped {
        state.relations.remove(rel_key);
        if rel_key.0 != "pg_temp" {
            state
                .dropped_tables
                .insert(rel_key.clone(), provenance.clone());
        }
    }
    dependencies::remove_owned_sequences(state, dropped)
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
