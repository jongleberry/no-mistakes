use super::super::named::CascadeVisited;
use super::RelationKey;
use crate::schema_state::{SchemaProvenance, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::schema_state::replay) fn column_dependents(
    state: &mut SchemaState,
    columns: &BTreeMap<RelationKey, BTreeSet<String>>,
    definite: bool,
    at: &SchemaProvenance,
) {
    column_dependents_in(state, columns, definite, at, &mut CascadeVisited::default());
}

pub(in crate::schema_state::replay::auxiliary) fn column_dependents_in(
    state: &mut SchemaState,
    columns: &BTreeMap<RelationKey, BTreeSet<String>>,
    definite: bool,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let mut dropped = Vec::new();
    let mut unknown = Vec::new();
    for (key, view) in state
        .relations
        .iter()
        .filter_map(|(key, rel)| rel.view.as_ref().map(|view| (key, view)))
    {
        for removed in view.dependencies.iter().filter_map(|key| columns.get(key)) {
            match &view.direct_columns {
                Some(used) if used.is_disjoint(removed) => (),
                Some(_) if definite => dropped.push(key.clone()),
                _ => unknown.push(key.clone()),
            }
        }
    }
    if !dropped.is_empty() {
        super::super::cascade_relation_dependents_in(state, &dropped, at, visited, false);
    }
    super::super::dependents::invalidate_possible_removals_in(
        state,
        &unknown,
        true,
        "view may depend on a dropped column",
        at,
        visited,
    );
}
