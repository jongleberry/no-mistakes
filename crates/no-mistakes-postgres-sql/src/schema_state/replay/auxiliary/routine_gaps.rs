use super::{arguments_use_search_path, named, Event};
use crate::schema_state::{
    OpaqueRoutineScope, SchemaFunctionKey, SchemaState, SqlSchemaFunctionRef,
};

pub(in crate::schema_state::replay) fn record_opaque_routine(
    state: &mut SchemaState,
    event: &Event,
    known_path: bool,
) {
    let scope = opaque_routine_scope(state, event, known_path);
    record_scope(state, scope);
}

pub(super) fn opaque_routine_scope(
    state: &SchemaState,
    event: &Event,
    known_path: bool,
) -> Option<OpaqueRoutineScope> {
    Some(match event {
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
        _ => return None,
    })
}

pub(super) fn record_scope(state: &mut SchemaState, scope: Option<OpaqueRoutineScope>) {
    if let Some(scope) = scope {
        state
            .opaque_routine_statements
            .insert(state.opaque_statements.len() - 1, scope);
    }
}

fn replacement(
    state: &SchemaState,
    target: &SqlSchemaFunctionRef,
    known_path: bool,
) -> OpaqueRoutineScope {
    if let Some(keys) = replacement_keys(state, target, known_path) {
        return OpaqueRoutineScope::Exact(
            keys.into_iter()
                .map(|key| {
                    let existed = state.functions.contains_key(&key);
                    (key, existed)
                })
                .collect(),
        );
    }
    let schemas = if let Some(schema) = &target.name.schema {
        Some([schema.clone()].into())
    } else {
        possible_creation_path(state, known_path).map(|path| path.iter().cloned().collect())
    };
    OpaqueRoutineScope::Unresolved(schemas)
}

pub(super) fn replacement_keys(
    state: &SchemaState,
    target: &SqlSchemaFunctionRef,
    known_path: bool,
) -> Option<Vec<SchemaFunctionKey>> {
    let path = possible_creation_path(state, known_path);
    if !matches!(path, Some([_])) && arguments_use_search_path(target.argument_types.as_deref()) {
        return None;
    }
    let schemas = match &target.name.schema {
        Some(schema) => std::slice::from_ref(schema),
        None => path?,
    };
    let arguments =
        named::canonical_arguments(state, target.argument_types.as_deref().unwrap_or_default());
    Some(
        schemas
            .iter()
            .filter(|schema| schema.as_str() != "pg_temp")
            .map(|schema| SchemaFunctionKey {
                schema: schema.clone(),
                name: target.name.name.clone(),
                argument_types: arguments.clone(),
            })
            .collect(),
    )
}

pub(super) fn possible_creation_path(state: &SchemaState, known_path: bool) -> Option<&[String]> {
    let path = known_path.then_some(state.search_path.as_slice())?;
    // Earlier unobserved namespaces may exist. A tracked object proves its namespace exists.
    let bound = path
        .iter()
        .position(|schema| schema != "pg_temp" && known_namespace(state, schema));
    let candidates = bound.map_or(path, |index| &path[..=index]);
    (!candidates.is_empty() && !candidates.iter().any(|schema| schema == "$user"))
        .then_some(candidates)
}

fn known_namespace(state: &SchemaState, schema: &str) -> bool {
    state.functions.keys().any(|key| key.schema == schema)
        || state.relations.keys().any(|(owner, _)| owner == schema)
        || state.enums.keys().any(|(owner, _)| owner == schema)
        || state.sequences.keys().any(|(owner, _)| owner == schema)
}
