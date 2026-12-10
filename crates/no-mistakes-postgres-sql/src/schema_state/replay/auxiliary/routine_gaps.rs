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
            let schemas = target.name.schema.clone().filter(|_| !cascade);
            OpaqueRoutineScope::Unresolved(schemas.map(|schema| [schema].into()))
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
    if let Some(key) = replacement_key(state, target, known_path) {
        let existed = state.functions.contains_key(&key);
        return OpaqueRoutineScope::Exact(vec![(key, existed)]);
    }
    let schemas = if let Some(schema) = &target.name.schema {
        Some([schema.clone()].into())
    } else {
        possible_creation_path(state, known_path).map(|path| path.iter().cloned().collect())
    };
    OpaqueRoutineScope::Unresolved(schemas)
}

pub(super) fn replacement_key(
    state: &SchemaState,
    target: &crate::schema_state::SqlSchemaFunctionRef,
    known_path: bool,
) -> Option<SchemaFunctionKey> {
    // Replay does not establish which schemas earlier in the path exist.
    if target.name.schema.is_none()
        && !matches!(possible_creation_path(state, known_path), Some([schema]) if !matches!(schema.as_str(), "pg_catalog" | "pg_temp"))
    {
        return None;
    }
    if !known_path && routine_depends_on_search_path(target) {
        return None;
    }
    Some(SchemaFunctionKey {
        schema: resolve::creation_schema(state, target.name.schema.as_deref()),
        name: target.name.name.clone(),
        argument_types: named::canonical_arguments(
            state,
            target.argument_types.as_deref().unwrap_or_default(),
        ),
    })
}

pub(super) fn possible_creation_path(state: &SchemaState, known_path: bool) -> Option<&[String]> {
    known_path
        .then_some(state.search_path.as_slice())
        .filter(|path| !path.iter().any(|schema| schema == "$user"))
}
