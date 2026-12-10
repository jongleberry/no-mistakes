use super::{named, uncertain};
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
    if let Some(schema) = &new.schema {
        let source_start = match (&target.name.schema, keys.as_slice()) {
            (Some(source), _) => state.routine_schema_start.get(source).copied(),
            (None, [key]) if exact => unqualified_source_start(state, &key.schema),
            _ => None,
        };
        if let Some(source_start) = source_start {
            if let Some(destination_start) = state.routine_schema_start.get_mut(schema) {
                *destination_start = (*destination_start).min(source_start);
            }
        } else {
            state.routine_schema_start.remove(schema);
        }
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

fn unqualified_source_start(state: &SchemaState, source: &str) -> Option<usize> {
    let end = state
        .search_path
        .iter()
        .position(|schema| schema == source)?;
    // An earlier schema with unknown inventory can shadow the tracked routine.
    state.search_path[..=end]
        .iter()
        .filter(|schema| schema.as_str() != "pg_temp")
        .try_fold(usize::MAX, |cutoff, schema| {
            Some(cutoff.min(*state.routine_schema_start.get(schema)?))
        })
}
