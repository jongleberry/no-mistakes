use super::{invalidate_functions, matches_relation, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay::auxiliary) fn invalidate_relation_cascade(
    state: &mut SchemaState,
    possible: &BTreeSet<RelationKey>,
    at: &SchemaProvenance,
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
    invalidate_functions(state, roots, at);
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

#[cfg(test)]
mod tests;
