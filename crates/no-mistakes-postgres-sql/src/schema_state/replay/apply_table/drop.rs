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
            Some(schema) => Some(schema.to_owned()),
            None => dropped_possible_schema(state, table)
                .or_else(|| unambiguous_persistent_schema(state, &table.name).map(str::to_owned)),
        };
        let cascade_unresolved = cascade && (!if_exists || state.has_relation_opacity());
        if let Some(schema) = dropped_schema {
            let key = (schema, table.name.clone());
            state.possible_tables.remove(&key);
            state.possible_creation_kinds.remove(&key);
            conditional::retire_gaps(state, std::slice::from_ref(&key));
            state.dropped_tables.insert(key, provenance.clone());
        }
        if cascade_unresolved {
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

fn dropped_possible_schema(state: &SchemaState, table: &SqlQualifiedName) -> Option<String> {
    if state.possible_tables.is_empty() {
        return None;
    }
    // The caller has ruled out a definite binding before the first possible table.
    resolve::effective_search_path(state)
        .into_iter()
        .take_while(|schema| {
            !super::super::possible_tables::may_have_untracked_binding(state, schema, &table.name)
        })
        .find(|schema| {
            state
                .possible_tables
                .contains_key(&(schema.clone(), table.name.clone()))
        })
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
    let renamed = renamed::possible_cascades(state, &dropped);
    let sequences = remove_dropped_tables(state, &dropped, provenance);
    if cascade {
        invalidate_possible_dependents(
            state,
            &descendants.uncertain,
            true,
            "DROP TABLE CASCADE may remove partition dependents",
            provenance,
        );
    }
    for key in descendants.uncertain {
        if !dropped.contains(&key) {
            state.possibly_removed_tables.insert(key.clone());
            possible.insert(key.clone());
            uncertain::retain_surviving_child(state, key, &dropped, cascade, provenance);
        }
    }
    if cascade {
        let roots: Vec<_> = dropped
            .iter()
            .filter(|key| !possible_replacements.contains(*key) && !renamed.contains(*key))
            .cloned()
            .chain(sequences)
            .chain(indexes)
            .collect();
        auxiliary::cascade_relation_dependents(state, &roots, provenance);
        possible.extend(renamed);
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

pub(in crate::schema_state::replay) fn mark_possible_drop(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    reason: &str,
    provenance: &SchemaProvenance,
) {
    let descendants = resolve::drop_descendant_closure(state, vec![key], cascade);
    let targets: Vec<_> = descendants
        .dropped
        .into_iter()
        .chain(descendants.uncertain)
        .collect();
    state
        .possibly_removed_tables
        .extend(targets.iter().cloned());
    invalidate_possible_dependents(state, &targets, cascade, reason, provenance);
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
    for parents in state.possible_tables.values_mut() {
        parents.retain(|parent| !dropped.contains(parent));
    }
    conditional::retire_gaps(state, &dropped.iter().cloned().collect::<Vec<_>>());
    for rel_key in dropped {
        state.possible_tables.remove(rel_key);
        state.possible_creation_kinds.remove(rel_key);
        state.possibly_removed_tables.remove(rel_key);
        state.relations.remove(rel_key);
        if rel_key.0 != "pg_temp" {
            state
                .dropped_tables
                .insert(rel_key.clone(), provenance.clone());
        }
    }
    dependencies::remove_owned_sequences(state, dropped)
}

mod conditional;
mod dependents;
pub(in crate::schema_state::replay) use conditional::record_conditional_drop;
use dependents::invalidate_possible_dependents;
mod markers;
mod rename;
mod renamed;
mod uncertain;
use markers::unambiguous_persistent_schema;
pub(in crate::schema_state::replay) use markers::{
    invalidate_created_table, invalidate_dropped_name, invalidate_opaque_presence, is_proven_absent,
};
pub(in crate::schema_state::replay) use rename::{
    handle_opaque_rename, mark_unmodeled_temp_rename, record_rename, record_unresolved_rename,
};

#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod tests;
