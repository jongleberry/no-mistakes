use super::function_keys;
use crate::schema_state::{SchemaFunctionKey, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};
use std::collections::BTreeSet;

mod coercion;

enum ViewCallResolution {
    Exact(SchemaFunctionKey),
    Widened(SchemaFunctionKey),
}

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
    known_path: bool,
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
        match resolve_view_call(state, call, &candidates, known_path) {
            Some(ViewCallResolution::Exact(key)) => {
                dependencies.exact.insert(key);
                continue;
            }
            Some(ViewCallResolution::Widened(key)) => {
                dependencies.candidates.insert(key);
                dependencies.names.insert(call.name.clone());
                continue;
            }
            None => {}
        }
        if has_unbound_signature(call) {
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
    known_path: bool,
) -> Option<ViewCallResolution> {
    if call.unsupported_count_syntax {
        return None;
    }
    let schema = call.name.schema.as_deref()?;
    let signature = super::super::canonical_arguments(state, call.argument_types.as_deref()?);
    // Arity filtering already proved the omitted tail is optional. An exact
    // supplied prefix outranks coercions, but two identical prefixes tie.
    let mut exact = candidates.iter().filter(|key| {
        !state.functions[*key].has_variadic_input() && key.argument_types.starts_with(&signature)
    });
    if let Some(key) = exact.next() {
        if exact.next().is_some() || !state.functions[key].has_proven_identity() {
            return None;
        }
        if key.argument_types.len() > signature.len()
            && candidates.iter().any(|other| {
                let function = &state.functions[other];
                function.has_variadic_input() || !function.has_proven_identity()
            })
        {
            return None;
        }
        return Some(ViewCallResolution::Exact(key.clone()));
    }
    let resolved: Vec<_> = candidates
        .iter()
        .map(|key| (key, &state.functions[key]))
        .collect();
    coercion::resolve_widened_call(
        state,
        schema,
        &call.name.name,
        &signature,
        &resolved,
        known_path,
    )
    .map(ViewCallResolution::Widened)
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

fn has_unbound_signature(call: &SqlSchemaFunctionRef) -> bool {
    if call.unsupported_count_syntax {
        return true;
    }
    match call.name.schema.as_deref() {
        Some("pg_catalog") => {
            call.name.name == "count" && call.argument_count == Some(0) && !call.count_star
        }
        // A visible declaration with matching arity cannot establish the argument types.
        Some(_) => true,
        None => false,
    }
}
