use super::{cascade_function, function_keys, invalidate_functions, resolve, routine_dependencies};
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event,
    SqlSchemaFunctionRef,
};

pub(super) fn apply(
    state: &mut SchemaState,
    target: &SqlSchemaFunctionRef,
    if_exists: bool,
    cascade: bool,
    event: &Event,
    at: &SchemaProvenance,
) {
    let keys = function_keys(state, &target.name, target.argument_types.as_deref());
    if target.name.schema.is_none()
        && keys.iter().any(|key| {
            state
                .search_path
                .iter()
                .take_while(|schema| **schema != key.schema)
                .any(|schema| schema == "$user")
        })
    {
        super::super::uncertain::invalidate_named_mutation(state, event, true, at);
        return;
    }
    if keys.is_empty() && cascade {
        routine_dependencies::invalidate_untracked_function(state, &target.name, true, at);
    }
    match keys.as_slice() {
        [key] if state.functions[key].has_proven_identity() => {
            if cascade {
                cascade_function(state, key, at);
            } else {
                state.functions.remove(key);
            }
        }
        [key]
            if target.name.schema.is_some()
                && target.argument_types.is_some()
                && !state.functions[key].has_proven_identity() =>
        {
            if cascade {
                invalidate_functions(state, vec![key.clone()], at);
            }
            state.functions.remove(key);
        }
        _ if keys
            .iter()
            .any(|key| !state.functions[key].has_proven_identity()) =>
        {
            super::super::uncertain::invalidate_named_mutation(state, event, true, at);
        }
        [] if if_exists && !state.has_relation_opacity() => (),
        _ if cascade => resolve::poison_all_defined(
            state,
            &Cat::ALL,
            "DROP FUNCTION CASCADE on an unresolved routine",
            at,
        ),
        _ => (),
    }
}
