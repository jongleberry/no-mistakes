use super::{function_keys, resolve};
use crate::schema_state::auxiliary::SchemaFunctionRelations;
use crate::schema_state::{
    SchemaFunctionKey, SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaCreateFunction,
    SqlSchemaFunctionRef,
};
use std::collections::{BTreeMap, BTreeSet};

mod effects;

type RelationKey = (String, String);

pub(super) fn bind(
    state: &SchemaState,
    calls: &[SqlSchemaFunctionRef],
) -> BTreeSet<SchemaFunctionKey> {
    calls
        .iter()
        .filter_map(|call| bound_function(state, call))
        .collect()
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
    for name in &create.body_relations {
        if let Some(key) = name
            .schema
            .as_ref()
            .and_then(|_| resolve::relation_key(state, name))
        {
            relations.exact.insert(key);
        } else {
            relations.candidates.insert(name.clone());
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
    let removed = remove_functions(state, exact);
    for key in removed {
        effects::drop_function(state, &key, true, at);
    }
    for dependent in dependent_functions(state, uncertain) {
        if let Some(function) = state.functions.get_mut(&dependent) {
            if !function.identity_uncertain {
                function.identity_uncertain = true;
                effects::drop_function(state, &dependent, false, at);
            }
        }
    }
}

fn matches_relation(name: &SqlQualifiedName, key: &RelationKey) -> bool {
    name.name == key.1 && name.schema.as_ref().is_none_or(|schema| *schema == key.0)
}

pub(in crate::schema_state::replay::auxiliary) fn cascade_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    at: &SchemaProvenance,
) {
    for removed in remove_functions(state, vec![key.clone()]) {
        effects::drop_function(state, &removed, true, at);
    }
}

fn remove_functions(
    state: &mut SchemaState,
    roots: Vec<SchemaFunctionKey>,
) -> BTreeSet<SchemaFunctionKey> {
    let removed = dependent_functions(state, roots);
    for key in &removed {
        state.functions.remove(key);
    }
    removed
}

fn dependent_functions(
    state: &SchemaState,
    mut pending: Vec<SchemaFunctionKey>,
) -> BTreeSet<SchemaFunctionKey> {
    if pending.is_empty() {
        return BTreeSet::new();
    }
    let mut callers = BTreeMap::<_, Vec<_>>::new();
    for (key, function) in &state.functions {
        for dependency in &function.function_dependencies {
            callers
                .entry(dependency.clone())
                .or_default()
                .push(key.clone());
        }
    }
    let mut visited = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if visited.insert(key.clone()) {
            if let Some(dependents) = callers.remove(&key) {
                pending.extend(dependents);
            }
        }
    }
    visited
}
