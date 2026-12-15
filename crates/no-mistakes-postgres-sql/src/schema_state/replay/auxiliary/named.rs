use super::super::resolve;
use crate::schema_state::{
    SchemaEnum, SchemaFunction, SchemaFunctionKey, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaAuxiliaryEvent as Event,
};
use sqlparser::ast::{AlterTypeAddValue, AlterTypeAddValuePosition, AlterTypeRenameValue};

mod comment;
mod drop_function;
mod expression_dependents;
mod resolve_names;
pub(in crate::schema_state::replay) use resolve_names::enum_key;
pub(in crate::schema_state::replay::auxiliary) use resolve_names::function_keys;
pub(in crate::schema_state::replay) use resolve_names::type_uses_search_path;
pub(super) use resolve_names::{builtin_argument_display, explicit_builtin_display};
pub(super) use resolve_names::{canonical_arguments, catalog_type_is_first};
mod routine_dependencies;
pub(super) use routine_dependencies::{
    cascade_function, cascade_relations_in, invalidate_domain_type_routines,
    invalidate_domain_type_routines_in, invalidate_functions, invalidate_relation_cascade,
    invalidate_relation_cascade_in, invalidate_untracked_function,
    invalidate_untracked_type_routines, rename_relation, view_function_dependencies,
    CascadeVisited,
};
mod types;
pub(super) use types::{
    drop_known_type, invalidate_possible_domain_cascade, matches_type_or_array,
};

pub(super) fn apply(state: &mut SchemaState, event: &Event, at: &SchemaProvenance) {
    match event {
        Event::CreateUnmodeledType { name } => {
            state.dropped_type_names.remove(&creation_key(state, name));
        }
        Event::CreateEnum { name, values } => {
            let key = creation_key(state, name);
            state.dropped_type_names.remove(&key);
            state.enums.insert(
                key,
                SchemaEnum {
                    values: values.clone(),
                    values_uncertain: false,
                    possibly_dropped: false,
                    comment: None,
                    provenance: at.clone(),
                },
            );
        }
        Event::AddEnumValue { name, change } => {
            if let Some(key) = enum_key(state, name) {
                add_enum_value(
                    &mut state.enums.get_mut(&key).expect("resolved enum").values,
                    change,
                );
            }
        }
        Event::RenameEnumValue { name, change } => {
            if let Some(key) = enum_key(state, name) {
                rename_enum_value(state.enums.get_mut(&key).expect("resolved enum"), change);
            }
        }
        Event::DropType {
            name,
            if_exists,
            cascade,
        } => types::drop(state, name, *if_exists, *cascade, event, at),
        Event::CreateFunction(create) => {
            let (schema, name) = creation_key(state, &create.target.name);
            let key = SchemaFunctionKey {
                schema,
                name,
                argument_types: canonical_arguments(
                    state,
                    create.target.argument_types.as_deref().unwrap_or(&[]),
                ),
            };
            let previous = state.functions.get(&key);
            let definite = (create.target.name.schema.is_some()
                || !state
                    .search_path
                    .iter()
                    .take_while(|schema| **schema != key.schema)
                    .any(|schema| schema == "$user"))
                && !key
                    .argument_types
                    .iter()
                    .any(|arg| type_uses_search_path(arg));
            if previous.is_none()
                || create.replace
                || (definite && previous.is_some_and(|function| !function.has_proven_identity()))
            {
                let comment = previous
                    .filter(|function| function.has_proven_identity())
                    .and_then(|function| function.comment.clone());
                let (function_dependencies, function_call_candidates) =
                    routine_dependencies::bind(state, &create.body_calls);
                let types = routine_dependencies::bind_types(state, create);
                let arguments = create
                    .arguments
                    .iter()
                    .cloned()
                    .zip(&types.signature)
                    .map(|(mut arg, identity)| {
                        arg.enum_type = identity
                            .as_ref()
                            .filter(|key| state.enums.contains_key(*key))
                            .cloned();
                        arg
                    })
                    .collect();
                state.functions.insert(
                    key,
                    SchemaFunction {
                        volatile: create.volatile,
                        type_dependencies: types.exact,
                        type_candidates: types.candidates,
                        function_dependencies,
                        function_call_candidates,
                        function_calls_incomplete: create.body_calls_incomplete,
                        relation_dependencies: routine_dependencies::bind_relations(state, create),
                        identity_uncertain: false,
                        definition_stale: false,
                        signature_type_identities: types.signature,
                        defaulted_inputs: create.defaulted_inputs,
                        definition: create.definition.clone(),
                        arguments,
                        body: create.body.clone(),
                        language: create.language.clone(),
                        returns_set: create.returns_set,
                        comment,
                        provenance: at.clone(),
                    },
                );
            }
        }
        Event::DropFunction {
            target,
            if_exists,
            cascade,
        } => drop_function::apply(state, target, *if_exists, *cascade, event, at),
        Event::Comment {
            object_type,
            name,
            argument_types,
            comment,
            ..
        } => {
            comment::apply(
                state,
                *object_type,
                name,
                argument_types.as_deref(),
                comment,
                at,
            );
        }
        _ => unreachable!("relation events are dispatched separately"),
    }
}

fn creation_key(state: &SchemaState, name: &SqlQualifiedName) -> (String, String) {
    (
        resolve::creation_schema(state, name.schema.as_deref()),
        name.name.clone(),
    )
}

fn add_enum_value(values: &mut Vec<String>, change: &AlterTypeAddValue) {
    if values.contains(&change.value.value) {
        return;
    }
    let index = match &change.position {
        None => Some(values.len()),
        Some(AlterTypeAddValuePosition::Before(label)) => {
            values.iter().position(|existing| existing == &label.value)
        }
        Some(AlterTypeAddValuePosition::After(label)) => values
            .iter()
            .position(|existing| existing == &label.value)
            .map(|i| i + 1),
    };
    if let Some(index) = index {
        values.insert(index, change.value.value.clone());
    }
}

fn rename_enum_value(enumeration: &mut SchemaEnum, change: &AlterTypeRenameValue) {
    if !enumeration.values.contains(&change.to.value) {
        if let Some(label) = enumeration
            .values
            .iter_mut()
            .find(|label| *label == &change.from.value)
        {
            label.clone_from(&change.to.value);
            return;
        }
    }
    enumeration.values_uncertain = true;
}
