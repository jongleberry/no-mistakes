use super::super::super::views;
use super::callers::dependent_functions;
use crate::schema_state::{SchemaFunctionKey, SchemaProvenance, SchemaState};
use std::collections::BTreeSet;

#[derive(Default)]
pub(in crate::schema_state::replay::auxiliary) struct CascadeVisited {
    pub(in crate::schema_state::replay::auxiliary) views: BTreeSet<(String, String)>,
    pub(in crate::schema_state::replay::auxiliary) functions: BTreeSet<SchemaFunctionKey>,
    pub(in crate::schema_state::replay::auxiliary) domains: BTreeSet<(String, String)>,
}

pub(super) fn drop_function_in(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    introduced_at: Option<&SchemaProvenance>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    super::super::expression_dependents::drop_function(state, key, introduced_at, at);
    let target = crate::schema_state::SqlQualifiedName {
        schema: Some(key.schema.clone()),
        name: key.name.clone(),
    };
    let mut dropped = Vec::new();
    let mut uncertain = Vec::new();
    for (relation, view) in state
        .relations
        .iter_mut()
        .filter_map(|(key, rel)| rel.view.as_mut().map(|view| (key, view)))
    {
        if introduced_at.is_some() && view.function_dependencies.contains(key) {
            dropped.push(relation.clone());
        } else if view.function_dependencies.contains(key)
            || view.function_candidates.contains(key)
            || view
                .function_call_candidates
                .iter()
                .any(|name| matches_name(name, &target))
        {
            view.dependencies_complete = false;
            uncertain.push(relation.clone());
        }
    }
    views::cascade_relation_dependents_in(state, &dropped, at, visited, false);
    views::invalidate_possible_removals_in(
        state,
        &uncertain,
        true,
        "DROP FUNCTION CASCADE may remove the view",
        at,
        visited,
    );
}

pub(super) fn invalidate_functions_in(
    state: &mut SchemaState,
    roots: Vec<SchemaFunctionKey>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    for dependent in dependent_functions(state, roots, true) {
        if !visited.functions.insert(dependent.clone()) {
            continue;
        }
        let Some(function) = state.functions.get_mut(&dependent) else {
            continue;
        };
        function.identity_uncertain = true;
        drop_function_in(state, &dependent, None, at, visited);
    }
}

pub(super) fn invalidate_view_calls(
    state: &mut SchemaState,
    name: &crate::schema_state::SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let roots: Vec<_> = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            let view = relation.view.as_ref()?;
            view.function_call_candidates
                .iter()
                .any(|candidate| matches_name(candidate, name))
                .then(|| key.clone())
        })
        .collect();
    views::invalidate_possible_removals(
        state,
        &roots,
        true,
        "DROP FUNCTION CASCADE may remove the view",
        at,
    );
}

fn matches_name(
    candidate: &crate::schema_state::SqlQualifiedName,
    target: &crate::schema_state::SqlQualifiedName,
) -> bool {
    candidate.name == target.name
        && (candidate.schema.is_none()
            || target.schema.is_none()
            || candidate.schema == target.schema)
}
