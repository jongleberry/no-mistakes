use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlQualifiedName};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn candidate_callers(
    state: &SchemaState,
    names: impl IntoIterator<Item = SqlQualifiedName>,
) -> Vec<SchemaFunctionKey> {
    let names: BTreeSet<_> = names.into_iter().collect();
    if names.is_empty() {
        return Vec::new();
    }
    let bare: BTreeSet<_> = names.iter().map(|name| &name.name).collect();
    let unqualified: BTreeSet<_> = names
        .iter()
        .filter(|name| name.schema.is_none())
        .map(|name| &name.name)
        .collect();
    state
        .functions
        .iter()
        .filter(|(_, function)| {
            function.function_call_candidates.iter().any(|candidate| {
                (candidate.schema.is_none() && bare.contains(&candidate.name))
                    || unqualified.contains(&candidate.name)
                    || names.contains(candidate)
            })
        })
        .map(|(key, _)| key.clone())
        .collect()
}

pub(super) fn dependent_functions(
    state: &SchemaState,
    mut pending: Vec<SchemaFunctionKey>,
    include_candidates: bool,
) -> BTreeSet<SchemaFunctionKey> {
    if pending.is_empty() {
        return BTreeSet::new();
    }
    let mut callers = BTreeMap::<_, Vec<_>>::new();
    let mut candidate_calls = BTreeMap::<_, Vec<_>>::new();
    for (key, function) in &state.functions {
        for dependency in &function.function_dependencies {
            callers
                .entry(dependency.clone())
                .or_default()
                .push(key.clone());
        }
        if include_candidates {
            for candidate in &function.function_call_candidates {
                candidate_calls
                    .entry(candidate.clone())
                    .or_default()
                    .push(key.clone());
            }
        }
    }
    let mut visited = BTreeSet::new();
    while let Some(key) = pending.pop() {
        if !include_candidates
            && state
                .functions
                .get(&key)
                .is_some_and(|f| f.identity_uncertain)
        {
            continue;
        }
        if !visited.insert(key.clone()) {
            continue;
        }
        if let Some(dependents) = callers.remove(&key) {
            pending.extend(dependents);
        }
        for schema in [Some(key.schema), None] {
            let candidate = SqlQualifiedName {
                schema,
                name: key.name.clone(),
            };
            if let Some(dependents) = candidate_calls.remove(&candidate) {
                pending.extend(dependents);
            }
        }
    }
    visited
}
