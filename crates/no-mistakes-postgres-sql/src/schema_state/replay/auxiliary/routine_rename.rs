use super::{named, uncertain};
use crate::schema_state::routine_gaps::OpaqueRoutineScope;
use crate::schema_state::{SchemaProvenance, SchemaState, SqlQualifiedName, SqlSchemaFunctionRef};

pub(super) fn apply(
    state: &mut SchemaState,
    target: &SqlSchemaFunctionRef,
    new: &SqlQualifiedName,
    conditional: bool,
    known_path: bool,
    at: &SchemaProvenance,
) {
    let keys = uncertain::routine_targets(state, target, false, known_path);
    let exact = known_path
        && !conditional
        && matches!(keys.as_slice(), [key] if state.functions[key].has_proven_identity());
    if let Some(destination) = &new.schema {
        let resolved = match keys.as_slice() {
            [key] if exact => Some(key.schema.as_str()),
            _ => None,
        };
        inherit_inventory_gaps(
            state,
            target.name.schema.as_ref(),
            resolved,
            known_path,
            destination,
        );
    }
    if keys.is_empty() {
        named::invalidate_untracked_function(state, &target.name, at);
        return;
    }
    let unproven_definitions: Vec<_> = keys
        .iter()
        .map(|key| !state.functions[key].has_proven_definition())
        .collect();
    named::invalidate_functions(state, keys.clone(), at);
    for (key, unproven) in keys.into_iter().zip(unproven_definitions) {
        let mut destination = key.clone();
        destination.name.clone_from(&new.name);
        if let Some(schema) = &new.schema {
            destination.schema.clone_from(schema);
        }
        if state.functions.contains_key(&destination) {
            continue;
        }
        if unproven {
            for scope in state.opaque_routine_statements.values_mut() {
                scope.propagate_move(&key, &destination);
            }
        }
        let function = if exact {
            state.functions.remove(&key).expect("resolved routine")
        } else {
            state.functions[&key].clone()
        };
        state.functions.insert(destination, function);
    }
}

fn inherit_inventory_gaps(
    state: &mut SchemaState,
    qualified: Option<&String>,
    resolved: Option<&str>,
    known_path: bool,
    destination: &str,
) {
    if state.last_routine_inventory_drop.is_none() {
        return;
    }
    let sources = match (qualified, known_path) {
        (Some(schema), _) => Some(std::slice::from_ref(schema)),
        (None, true) => {
            let end = resolved
                .and_then(|source| state.search_path.iter().position(|schema| schema == source))
                .map_or(state.search_path.len(), |index| index + 1);
            Some(&state.search_path[..end])
        }
        (None, false) => None,
    };
    let inherited = state
        .opaque_routine_statements
        .iter()
        .filter(|(index, scope)| {
            matches!(scope, OpaqueRoutineScope::InventoryDrop { .. })
                && sources.is_none_or(|schemas| {
                    schemas
                        .iter()
                        .filter(|schema| qualified.is_some() || schema.as_str() != "pg_temp")
                        .any(|schema| {
                            state.opaque_routine_applies(**index, Some(schema)) == Some(true)
                        })
                })
        })
        .map(|(index, _)| *index)
        .collect::<Vec<_>>();
    if !inherited.is_empty() {
        state
            .routine_inventory_imports
            .entry(destination.into())
            .or_default()
            .extend(inherited);
    }
}
