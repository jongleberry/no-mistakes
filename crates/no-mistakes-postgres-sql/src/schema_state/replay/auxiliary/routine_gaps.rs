use super::{named, resolve, routine_depends_on_search_path, Event};
use crate::schema_state::{OpaqueRoutineScope, SchemaFunctionKey, SchemaState};

pub(in crate::schema_state::replay) fn record_opaque_routine(
    state: &mut SchemaState,
    event: &Event,
    known_path: bool,
) {
    let scope = match event {
        Event::CreateFunction(create) => replacement(state, &create.target, known_path),
        Event::ConditionalRoutineMutation {
            target,
            replace: true,
            cascade: false,
        } => replacement(state, target, known_path),
        Event::ConditionalRoutineMutation {
            target, cascade, ..
        }
        | Event::DropFunction {
            target, cascade, ..
        } => {
            // A cascade can change routines in schemas beyond its target.
            let schema = target.name.schema.clone().filter(|_| !cascade);
            OpaqueRoutineScope::Unresolved(schema)
        }
        Event::RenameFunction { .. } => OpaqueRoutineScope::Unresolved(None),
        _ => return,
    };
    state
        .opaque_routine_statements
        .insert(state.opaque_statements.len() - 1, scope);
}

fn replacement(
    state: &SchemaState,
    target: &crate::schema_state::SqlSchemaFunctionRef,
    known_path: bool,
) -> OpaqueRoutineScope {
    if !known_path && routine_depends_on_search_path(target) {
        return OpaqueRoutineScope::Unresolved(target.name.schema.clone());
    }
    let key = SchemaFunctionKey {
        schema: resolve::creation_schema(state, target.name.schema.as_deref()),
        name: target.name.name.clone(),
        argument_types: named::canonical_arguments(
            state,
            target.argument_types.as_deref().unwrap_or_default(),
        ),
    };
    OpaqueRoutineScope::Exact {
        existed: state.functions.contains_key(&key),
        key,
    }
}
