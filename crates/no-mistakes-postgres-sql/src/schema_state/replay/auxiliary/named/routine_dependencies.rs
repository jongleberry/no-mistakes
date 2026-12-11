use super::{function_keys, resolve};
use crate::schema_state::auxiliary::SchemaFunctionRelations;
use crate::schema_state::{
    SchemaFunctionKey, SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaCreateFunction,
    SqlSchemaFunctionRef,
};
use std::collections::BTreeSet;

mod callers;
use callers::candidate_callers;

mod effects;
pub(in crate::schema_state::replay::auxiliary) use effects::CascadeVisited;
mod uncertain_relations;
pub(in crate::schema_state::replay::auxiliary) use uncertain_relations::{
    invalidate_domain_type_routines, invalidate_relation_cascade, invalidate_relation_cascade_in,
    invalidate_role_domain_routines, invalidate_untracked_type_routines,
};
mod types;
pub(super) use types::bind_types;
mod view_calls;
pub(in crate::schema_state::replay::auxiliary) use view_calls::view_function_dependencies;

type RelationKey = (String, String);

pub(super) fn bind(
    state: &SchemaState,
    calls: &[SqlSchemaFunctionRef],
) -> (BTreeSet<SchemaFunctionKey>, BTreeSet<SqlQualifiedName>) {
    let mut exact = BTreeSet::new();
    let mut candidates = BTreeSet::new();
    for call in calls {
        if let Some(key) = bound_function(state, call) {
            exact.insert(key);
        } else {
            candidates.insert(call.name.clone());
        }
    }
    (exact, candidates)
}

fn bound_function(state: &SchemaState, call: &SqlSchemaFunctionRef) -> Option<SchemaFunctionKey> {
    call.name.schema.as_ref()?;
    let signature = call.argument_types.as_deref()?;
    function_keys(state, &call.name, Some(signature))
        .into_iter()
        .find(|key| {
            let function = &state.functions[key];
            !function.identity_uncertain
                && !function.arguments.iter().any(|arg| {
                    arg.mode
                        .as_deref()
                        .is_some_and(|mode| mode.eq_ignore_ascii_case("VARIADIC"))
                })
        })
}

pub(super) fn bind_relations(
    state: &SchemaState,
    create: &SqlSchemaCreateFunction,
) -> SchemaFunctionRelations {
    let mut relations = SchemaFunctionRelations {
        incomplete: !create.body_relations_complete,
        ..Default::default()
    };
    let signature_relations = create
        .argument_and_result_types
        .iter()
        .chain(&create.body_types)
        .filter_map(|data_type| super::super::type_references::relation_type(data_type));
    for name in create
        .body_relations
        .iter()
        .cloned()
        .chain(signature_relations)
    {
        if let Some(key) = name
            .schema
            .as_ref()
            .and_then(|_| resolve::relation_key(state, &name))
        {
            relations.exact.insert(key);
        } else {
            relations.candidates.insert(name);
        }
    }
    relations
}

pub(in crate::schema_state::replay::auxiliary) fn rename_relation(
    state: &mut SchemaState,
    old: &RelationKey,
    new: &RelationKey,
) {
    for function in state.functions.values_mut() {
        let deps = &mut function.relation_dependencies;
        let exact = deps.exact.remove(old);
        if exact {
            deps.exact.insert(new.clone());
        }
        let candidate = deps
            .candidates
            .iter()
            .any(|name| matches_relation(name, old));
        function.definition_stale |= exact || candidate || deps.incomplete;
        if candidate {
            deps.candidates.insert(SqlQualifiedName {
                schema: Some(new.0.clone()),
                name: new.1.clone(),
            });
        }
    }
}

pub(in crate::schema_state::replay::auxiliary) fn cascade_relations_in(
    state: &mut SchemaState,
    deleted: &BTreeSet<RelationKey>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let mut exact = Vec::new();
    let mut uncertain = Vec::new();
    for (key, function) in &state.functions {
        let relations = &function.relation_dependencies;
        let bound = !relations.exact.is_disjoint(deleted);
        if bound && !function.identity_uncertain {
            exact.push(key.clone());
        } else if bound
            || relations.incomplete
            || relations
                .candidates
                .iter()
                .any(|name| deleted.iter().any(|key| matches_relation(name, key)))
        {
            uncertain.push(key.clone());
        }
    }
    finish_drops(state, exact, at, visited);
    effects::invalidate_functions_in(state, uncertain, at, visited);
}

fn matches_relation(name: &SqlQualifiedName, key: &RelationKey) -> bool {
    name.name == key.1 && name.schema.as_ref().is_none_or(|schema| *schema == key.0)
}

pub(in crate::schema_state::replay::auxiliary) fn cascade_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    at: &SchemaProvenance,
) {
    finish_drops(state, vec![key.clone()], at, &mut CascadeVisited::default());
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_untracked_function(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    super::expression_dependents::invalidate_untracked_function(state, name, at);
    effects::invalidate_view_calls(state, name, at);
    let candidates = candidate_callers(state, name);
    invalidate_functions(state, candidates, at);
}

fn finish_drops(
    state: &mut SchemaState,
    roots: Vec<SchemaFunctionKey>,
    at: &SchemaProvenance,
    visited: &mut CascadeVisited,
) {
    let affected = callers::dependent_functions(state, roots.clone(), true);
    let exact = callers::dependent_functions(state, roots, false);
    let removed: Vec<_> = exact
        .iter()
        .filter_map(|key| {
            state
                .functions
                .remove(key)
                .map(|function| (key, function.provenance))
        })
        .collect();
    for (key, introduced) in removed {
        effects::drop_function_in(state, key, Some(&introduced), at, visited);
    }
    effects::invalidate_functions_in(
        state,
        affected.difference(&exact).cloned().collect(),
        at,
        visited,
    );
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_functions(
    state: &mut SchemaState,
    roots: Vec<SchemaFunctionKey>,
    at: &SchemaProvenance,
) {
    effects::invalidate_functions_in(state, roots, at, &mut CascadeVisited::default());
}
