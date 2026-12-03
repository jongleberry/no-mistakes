use super::{function_keys, resolve};
use crate::schema_state::auxiliary::SchemaFunctionRelations;
use crate::schema_state::{
    SchemaFunctionKey, SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaCreateFunction,
    SqlSchemaFunctionRef,
};
use std::collections::BTreeSet;

mod callers;
use callers::{candidate_callers, dependent_functions};

mod effects;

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
        .find(|key| !state.functions[key].identity_uncertain)
}

pub(in crate::schema_state::replay::auxiliary) fn view_function_dependencies(
    state: &SchemaState,
    calls: &[SqlSchemaFunctionRef],
) -> (BTreeSet<SchemaFunctionKey>, BTreeSet<SchemaFunctionKey>) {
    let mut candidates = BTreeSet::new();
    let mut dependencies = BTreeSet::new();
    for call in calls {
        if let Some(key) = bound_function(state, call) {
            dependencies.insert(key);
        } else {
            candidates.extend(function_keys(state, &call.name, None));
        }
    }
    (candidates, dependencies)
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
        if deps.exact.remove(old) {
            deps.exact.insert(new.clone());
        }
        if deps
            .candidates
            .iter()
            .any(|name| matches_relation(name, old))
        {
            deps.candidates.insert(SqlQualifiedName {
                schema: Some(new.0.clone()),
                name: new.1.clone(),
            });
        }
    }
}

pub(in crate::schema_state::replay::auxiliary) fn cascade_relations(
    state: &mut SchemaState,
    deleted: &BTreeSet<RelationKey>,
    at: &SchemaProvenance,
) {
    if deleted.is_empty() {
        return;
    }
    let mut exact = Vec::new();
    let mut uncertain = Vec::new();
    for (key, function) in &state.functions {
        let relations = &function.relation_dependencies;
        if !relations.exact.is_disjoint(deleted) && !function.identity_uncertain {
            exact.push(key.clone());
        } else if relations.incomplete
            || relations
                .candidates
                .iter()
                .any(|name| deleted.iter().any(|key| matches_relation(name, key)))
        {
            uncertain.push(key.clone());
        }
    }
    finish_drops(state, exact, at);
    invalidate_functions(state, uncertain, at);
}

fn matches_relation(name: &SqlQualifiedName, key: &RelationKey) -> bool {
    name.name == key.1 && name.schema.as_ref().is_none_or(|schema| *schema == key.0)
}

pub(in crate::schema_state::replay::auxiliary) fn cascade_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    at: &SchemaProvenance,
) {
    finish_drops(state, vec![key.clone()], at);
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_untracked_function(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    at: &SchemaProvenance,
) {
    super::expression_dependents::invalidate_untracked_function(state, name, at);
    let candidates = candidate_callers(state, std::iter::once(name.clone()));
    invalidate_functions(state, candidates, at);
}

fn finish_drops(state: &mut SchemaState, roots: Vec<SchemaFunctionKey>, at: &SchemaProvenance) {
    let removed: Vec<_> = dependent_functions(state, roots, false)
        .into_iter()
        .filter_map(|key| {
            state
                .functions
                .remove(&key)
                .map(|function| (key, function.provenance))
        })
        .collect();
    for (key, introduced) in &removed {
        effects::drop_function(state, key, Some(introduced), at);
    }
    let candidates = candidate_callers(
        state,
        removed.into_iter().map(|(key, _)| SqlQualifiedName {
            schema: Some(key.schema),
            name: key.name,
        }),
    );
    invalidate_functions(state, candidates, at);
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_functions(
    state: &mut SchemaState,
    roots: Vec<SchemaFunctionKey>,
    at: &SchemaProvenance,
) {
    for dependent in dependent_functions(state, roots, true) {
        let Some(function) = state.functions.get_mut(&dependent) else {
            continue;
        };
        function.identity_uncertain = true;
        effects::drop_function(state, &dependent, None, at);
    }
}
