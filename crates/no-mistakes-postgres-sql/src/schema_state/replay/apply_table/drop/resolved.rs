use super::super::super::{alter, auxiliary, dependencies, resolve};
use super::dependents::{cascade_proven_dependents, invalidate_possible_dependents};
use super::{conditional, owned_index_keys, renamed, uncertain};
use crate::schema_state::{SchemaProvenance, SchemaState};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay) fn drop_resolved_key(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    provenance: &SchemaProvenance,
) {
    drop_resolved_keys(
        state,
        vec![key],
        cascade,
        &BTreeSet::new(),
        provenance,
        false,
    );
}

pub(in crate::schema_state::replay) fn drop_resolved_keys(
    state: &mut SchemaState,
    keys: Vec<(String, String)>,
    cascade: bool,
    possible_replacements: &BTreeSet<(String, String)>,
    provenance: &SchemaProvenance,
    proven_target: bool,
) {
    if keys.is_empty() {
        return;
    }
    let proven_roots = proven_target && super::markers::table_roots_are_proven(state, &keys);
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
        uncertain::remove_replacements_of_dropped_parents(state, &dropped, cascade, &mut possible);
    dropped.extend(replacements);
    let renamed = renamed::possible_cascades(state, &dropped);
    let sequences = remove_dropped_tables(state, &dropped, provenance);
    let uncertain_children: Vec<_> = descendants
        .uncertain
        .into_iter()
        .filter(|key| !dropped.contains(key))
        .collect();
    for key in &uncertain_children {
        state.possibly_removed_tables.insert(key.clone());
        uncertain::retain_surviving_child(state, key.clone(), &dropped, cascade, provenance);
    }
    if cascade {
        let tables = dropped
            .iter()
            .filter(|key| !possible_replacements.contains(*key) && !renamed.contains(*key));
        let other_roots = sequences.into_iter().chain(indexes);
        cascade_proven_dependents(state, tables, other_roots, provenance, proven_roots);
        invalidate_possible_dependents(
            state,
            &uncertain_children,
            true,
            "DROP TABLE CASCADE may remove partition dependents",
            provenance,
        );
        possible.extend(renamed);
        let possible_deps: BTreeSet<_> = possible
            .iter()
            .chain(&uncertain_children)
            .cloned()
            .collect();
        dependencies::invalidate_possible_relation_dependencies(state, &possible_deps, provenance);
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

fn remove_dropped_tables(
    state: &mut SchemaState,
    dropped: &BTreeSet<(String, String)>,
    provenance: &SchemaProvenance,
) -> Vec<(String, String)> {
    for parents in state.possible_tables.values_mut() {
        parents.retain(|parent| !dropped.contains(parent));
    }
    conditional::retire_gaps(state, dropped);
    for rel_key in dropped {
        state.possible_tables.remove(rel_key);
        state.possible_creation_kinds.remove(rel_key);
        state.possibly_removed_tables.remove(rel_key);
        state.relations.remove(rel_key);
        state.sync_relation_namespace(rel_key);
        if rel_key.0 != "pg_temp" {
            state
                .dropped_tables
                .insert(rel_key.clone(), provenance.clone());
        }
    }
    dependencies::remove_owned_sequences(state, dropped)
}
