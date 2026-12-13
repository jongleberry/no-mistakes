use super::super::types::matches_type_or_array;
use super::{effects, invalidate_functions, matches_relation, CascadeVisited, RelationKey};
use crate::schema_state::replay::auxiliary::domains::RoleDomain;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay::auxiliary) fn invalidate_relation_cascade(
    state: &mut SchemaState,
    possible: &BTreeSet<RelationKey>,
    at: &SchemaProvenance,
) {
    invalidate_relation_cascade_in(state, possible, at, &mut CascadeVisited::default());
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_relation_cascade_in(
    state: &mut SchemaState,
    possible: &BTreeSet<RelationKey>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let roots = state
        .functions
        .iter()
        .filter(|(_, function)| {
            let dependencies = &function.relation_dependencies;
            dependencies.incomplete
                || !dependencies.exact.is_disjoint(possible)
                || dependencies
                    .candidates
                    .iter()
                    .any(|candidate| possible.iter().any(|key| matches_relation(candidate, key)))
        })
        .map(|(key, _)| key.clone())
        .collect();
    effects::invalidate_functions_in(state, roots, at, visited);
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_untracked_type_routines(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let roots = state
        .functions
        .iter()
        .filter(|(_, function)| {
            function
                .relation_dependencies
                .candidates
                .iter()
                .any(|candidate| {
                    candidate.name == name.name
                        && (candidate.schema.is_none()
                            || name.schema.is_none()
                            || candidate.schema == name.schema)
                })
        })
        .map(|(key, _)| key.clone())
        .collect();
    invalidate_functions(state, roots, at);
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_domain_type_routines(
    state: &mut SchemaState,
    domains: &BTreeSet<RelationKey>,
    include_bound: bool,
    at: &SchemaProvenance,
) {
    invalidate_domain_type_routines_in(
        state,
        domains,
        include_bound,
        at,
        &mut CascadeVisited::default(),
    );
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_domain_type_routines_in(
    state: &mut SchemaState,
    domains: &BTreeSet<RelationKey>,
    include_bound: bool,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    if domains.is_empty() {
        return;
    }
    let roots = state
        .functions
        .iter()
        .filter(|(_, function)| {
            (include_bound && !function.type_dependencies.is_disjoint(domains))
                || function.type_candidates.iter().any(|candidate| {
                    domains
                        .iter()
                        .any(|key| matches_type_or_array(candidate, key))
                })
        })
        .map(|(key, _)| key.clone())
        .collect();
    effects::invalidate_functions_in(state, roots, at, visited);
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_role_domain_routines(
    state: &mut SchemaState,
    domain: &RoleDomain,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let roots = state
        .functions
        .iter()
        .filter(|(_, function)| {
            function
                .type_candidates
                .iter()
                .any(|candidate| domain.matches(candidate.schema.as_deref(), &candidate.name))
        })
        .map(|(key, _)| key.clone())
        .collect();
    effects::invalidate_functions_in(state, roots, at, visited);
}

#[cfg(test)]
mod tests;
