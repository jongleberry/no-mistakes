use super::{named, Event};
use crate::schema_state::{
    object_type_identity, OpaqueRoutineScope, SchemaFunctionKey, SchemaState, SqlQualifiedName,
    SqlSchemaFunctionRef,
};

pub(in crate::schema_state::replay) fn record_opaque_routine(
    state: &mut SchemaState,
    event: &Event,
    known_path: bool,
) {
    let scope = opaque_routine_scope(state, event, known_path);
    record_scope(state, scope);
}

/// A routine declaration whose body never parsed leaves replay without any
/// definition for a routine it may have created. Only the broadest scope is
/// honest: the target schema cannot be trusted from a failed parse, and the
/// search path may be unknown, so the gap applies in every schema.
pub(in crate::schema_state::replay) fn record_failed_routine_declaration(state: &mut SchemaState) {
    record_scope(state, Some(OpaqueRoutineScope::Unresolved(None)));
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
    let argument_types = target.argument_types.as_deref().unwrap_or_default();
    if argument_types
        .iter()
        .any(|ty| named::type_uses_search_path(ty) && !type_binding_is_known(state, ty, known_path))
    {
        return None;
    }
    let schemas = match &target.name.schema {
        Some(schema) => std::slice::from_ref(schema),
        None => path?,
    };
    let arguments = named::canonical_arguments(state, argument_types);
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

fn type_binding_is_known(state: &SchemaState, ty: &str, known_path: bool) -> bool {
    // Types use the full search path, including schemas beyond the creation namespace.
    let Some(first) = state.search_path.first() else {
        return false;
    };
    if !known_path || first == "$user" {
        return false;
    }
    let identity = object_type_identity(ty, state, &state.search_path);
    if let Some(key) = &identity {
        let row = state.possibly_removed_tables.contains(key);
        let enumeration = state.enums.get(key).is_some_and(|e| e.possibly_dropped);
        if row || enumeration || state.uncertain_domains.contains(key) {
            return false;
        }
    }
    state.search_path.len() == 1
        || catalog_argument_precedes_temp(state, ty)
        || identity.is_some_and(|(owner, _)| owner == *first)
}

fn catalog_argument_precedes_temp(state: &SchemaState, ty: &str) -> bool {
    let position = |name: &str| state.search_path.iter().position(|schema| schema == name);
    let catalog = position("pg_catalog");
    let temporary = position("pg_temp");
    named::builtin_argument_display(ty).is_some()
        && temporary.is_some_and(|temp| catalog.is_none_or(|catalog| catalog < temp))
        && named::catalog_type_is_first(
            state,
            &SqlQualifiedName {
                schema: None,
                name: "bpchar".into(),
            },
        )
}

pub(super) fn argument_matches(
    state: &SchemaState,
    raw: &str,
    bound: &str,
    limit_path: bool,
) -> bool {
    if let Some(display) = named::explicit_builtin_display(raw) {
        return display == bound;
    }
    if raw == bound || named::builtin_argument_display(raw) == Some(bound) {
        return true;
    }
    if !named::type_uses_search_path(raw) {
        return false;
    }
    if limit_path && type_binding_is_known(state, raw, true) {
        return named::canonical_arguments(state, &[raw.to_owned()])[0] == bound;
    }
    let parts = crate::decoded_parts(bound);
    if crate::decoded_parts(raw).last() != parts.last() {
        return false;
    }
    match parts.as_slice() {
        [owner, _] if limit_path => {
            matches!(owner.as_str(), "pg_catalog" | "pg_temp")
                || state
                    .search_path
                    .iter()
                    .any(|schema| schema == owner || schema == "$user")
        }
        _ => true,
    }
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
