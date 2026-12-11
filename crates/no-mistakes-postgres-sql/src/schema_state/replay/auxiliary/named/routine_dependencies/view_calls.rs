use super::function_keys;
use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};
use std::collections::BTreeSet;

#[derive(Default)]
pub(in crate::schema_state::replay::auxiliary) struct ViewFunctionDependencies {
    pub(in crate::schema_state::replay::auxiliary) exact: BTreeSet<SchemaFunctionKey>,
    pub(in crate::schema_state::replay::auxiliary) candidates: BTreeSet<SchemaFunctionKey>,
    pub(in crate::schema_state::replay::auxiliary) names: BTreeSet<SqlQualifiedName>,
    pub(in crate::schema_state::replay::auxiliary) unbound_signature: Option<SqlQualifiedName>,
}

impl ViewFunctionDependencies {
    pub(in crate::schema_state::replay::auxiliary) fn has_unbound_call(&self) -> bool {
        self.unbound_signature.is_some()
            || crate::schema_state::auxiliary::view_calls::unbound_call(
                &self.names,
                &self.candidates,
            )
            .is_some()
    }
}

pub(in crate::schema_state::replay::auxiliary) fn view_function_dependencies<'a>(
    state: &SchemaState,
    calls: impl IntoIterator<Item = &'a SqlSchemaFunctionRef>,
) -> ViewFunctionDependencies {
    let mut dependencies = ViewFunctionDependencies::default();
    for call in calls {
        let candidates = function_keys(state, &call.name, None)
            .into_iter()
            .filter(|key| {
                call.argument_count
                    .is_none_or(|count| accepts_arity(state, key, count))
            })
            .collect::<Vec<_>>();
        if let Some(key) = resolve_view_call(state, call, &candidates) {
            dependencies.exact.insert(key);
            continue;
        }
        if has_unbound_signature(call, &candidates) {
            dependencies
                .unbound_signature
                .get_or_insert_with(|| call.name.clone());
        }
        dependencies.candidates.extend(candidates);
        dependencies.names.insert(call.name.clone());
    }
    dependencies
}

fn resolve_view_call(
    state: &SchemaState,
    call: &SqlSchemaFunctionRef,
    candidates: &[SchemaFunctionKey],
) -> Option<SchemaFunctionKey> {
    if call.unsupported_count_syntax {
        return None;
    }
    call.name.schema.as_ref()?;
    let signature = super::super::canonical_arguments(state, call.argument_types.as_deref()?);
    let default_match = candidates.iter().find(|key| {
        let function = &state.functions[*key];
        !function.has_variadic_input()
            && key.argument_types.len() > signature.len()
            && key.argument_types.starts_with(&signature)
    });
    if let Some(key) = default_match {
        // Only prove omitted defaults when there are no competing declarations.
        return (candidates.len() == 1 && state.functions[key].has_proven_identity())
            .then(|| key.clone());
    }
    candidates
        .iter()
        .find(|key| {
            let function = &state.functions[*key];
            key.argument_types == signature
                && function.has_proven_identity()
                && !function.has_variadic_input()
        })
        .cloned()
}

fn accepts_arity(state: &SchemaState, key: &SchemaFunctionKey, count: usize) -> bool {
    let function = &state.functions[key];
    let inputs = key.argument_types.len();
    if function.has_variadic_input() {
        // A positional variadic parameter consumes at least one argument.
        count >= inputs
    } else {
        (inputs.saturating_sub(function.defaulted_inputs)..=inputs).contains(&count)
    }
}

fn has_unbound_signature(call: &SqlSchemaFunctionRef, candidates: &[SchemaFunctionKey]) -> bool {
    if call.unsupported_count_syntax {
        return true;
    }
    match call.name.schema.as_deref() {
        Some("pg_catalog") => {
            call.name.name == "count" && call.argument_count == Some(0) && !call.count_star
        }
        Some(_) => {
            candidates.len() != 1
                || call.argument_types.is_some()
                // Omitted defaults only match when the supplied types prove the prefix.
                || call
                    .argument_count
                    .is_some_and(|count| count < candidates[0].argument_types.len())
        }
        None => false,
    }
}
