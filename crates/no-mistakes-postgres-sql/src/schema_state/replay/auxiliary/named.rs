use super::super::resolve;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaEnum, SchemaFunction, SchemaFunctionKey, SchemaProvenance,
    SchemaState, SqlQualifiedName, SqlSchemaAuxiliaryEvent as Event,
};
use sqlparser::ast::{AlterTypeAddValue, AlterTypeAddValuePosition, AlterTypeRenameValue};

mod comment;
mod expression_dependents;
mod resolve_names;
pub(super) use resolve_names::builtin_argument_display;
pub(in crate::schema_state::replay) use resolve_names::enum_key;
pub(in crate::schema_state::replay::auxiliary) use resolve_names::function_keys;
use resolve_names::known_type_dependencies;
pub(super) use resolve_names::{canonical_arguments, catalog_type_is_first};
pub(in crate::schema_state::replay) use resolve_names::{enum_reference, type_uses_search_path};
mod routine_dependencies;
pub(super) use routine_dependencies::{
    cascade_function, cascade_relations, invalidate_functions, invalidate_relation_cascade,
    invalidate_untracked_function, invalidate_untracked_type_routines, rename_relation,
    view_function_dependencies,
};
mod types;

pub(super) fn apply(state: &mut SchemaState, event: &Event, at: &SchemaProvenance) {
    match event {
        Event::CreateEnum { name, values } => {
            state.enums.insert(
                creation_key(state, name),
                SchemaEnum {
                    values: values.clone(),
                    values_uncertain: false,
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
        } => types::drop(state, name, *if_exists, *cascade, at),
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
            if previous.is_none() || create.replace {
                let comment = previous
                    .filter(|function| function.has_proven_identity())
                    .and_then(|function| function.comment.clone());
                let (function_dependencies, function_call_candidates) =
                    routine_dependencies::bind(state, &create.body_calls);
                state.functions.insert(
                    key,
                    SchemaFunction {
                        type_dependencies: known_type_dependencies(
                            state,
                            create
                                .argument_and_result_types
                                .iter()
                                .chain(&create.body_types),
                        ),
                        function_dependencies,
                        function_call_candidates,
                        function_calls_incomplete: create.body_calls_incomplete,
                        relation_dependencies: routine_dependencies::bind_relations(state, create),
                        identity_uncertain: false,
                        definition_stale: false,
                        definition: create.definition.clone(),
                        arguments: create
                            .arguments
                            .iter()
                            .cloned()
                            .map(|mut arg| {
                                arg.enum_type = enum_reference(state, &arg.data_type);
                                arg
                            })
                            .collect(),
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
        } => {
            let keys = function_keys(state, &target.name, target.argument_types.as_deref());
            if keys.is_empty() && *cascade {
                routine_dependencies::invalidate_untracked_function(state, &target.name, at);
            }
            match keys.as_slice() {
                [key] if state.functions[key].has_proven_identity() => {
                    if *cascade {
                        cascade_function(state, key, at);
                    } else {
                        state.functions.remove(key);
                    }
                }
                _ if keys
                    .iter()
                    .any(|key| !state.functions[key].has_proven_identity()) =>
                {
                    super::uncertain::invalidate_named_mutation(state, event, true, at);
                }
                [] if *if_exists && state.opaque_statements.is_empty() => (),
                _ if *cascade => resolve::poison_all_defined(
                    state,
                    &Cat::ALL,
                    "DROP FUNCTION CASCADE on an unresolved routine",
                    at,
                ),
                _ => (),
            }
        }
        Event::Comment {
            object_type,
            name,
            argument_types,
            comment,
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
