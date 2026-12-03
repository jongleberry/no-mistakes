use super::super::resolve;
use super::views;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaEnum, SchemaFunction, SchemaFunctionKey, SchemaProvenance,
    SchemaState, SqlQualifiedName, SqlSchemaAuxiliaryEvent as Event,
};
use sqlparser::ast::{AlterTypeAddValue, AlterTypeAddValuePosition};
use std::collections::BTreeSet;

mod comment;
mod expression_dependents;
mod resolve_names;
pub(in crate::schema_state::replay::auxiliary) use resolve_names::enum_key;
pub(in crate::schema_state::replay) use resolve_names::enum_reference;
pub(in crate::schema_state::replay::auxiliary) use resolve_names::function_keys;
use resolve_names::{canonical_arguments, known_type_dependencies};
mod routine_dependencies;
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
                let comment = previous.and_then(|function| function.comment.clone());
                state.functions.insert(
                    key,
                    SchemaFunction {
                        type_dependencies: known_type_dependencies(
                            state,
                            create.argument_and_result_types.iter(),
                        ),
                        function_dependencies: routine_dependencies::bind(
                            state,
                            &create.body_calls,
                        ),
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
            match keys.as_slice() {
                [key] => {
                    state.functions.remove(key);
                    if *cascade {
                        cascade_function(state, key, at);
                    }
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

pub(super) fn cascade_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    at: &SchemaProvenance,
) {
    for removed in routine_dependencies::remove_cascade(state, key) {
        drop_function_effects(state, &removed, at);
    }
}

fn drop_function_effects(state: &mut SchemaState, key: &SchemaFunctionKey, at: &SchemaProvenance) {
    expression_dependents::drop_function(state, key, at);
    let mut dropped = Vec::new();
    for (relation, view) in state
        .relations
        .iter_mut()
        .filter_map(|(key, rel)| rel.view.as_mut().map(|view| (key, view)))
    {
        if view.function_dependencies.contains(key) {
            dropped.push(relation.clone());
        } else if view.function_candidates.contains(key) {
            view.dependencies_complete = false;
        }
    }
    views::cascade_relation_dependents(state, &dropped, at);
}

pub(super) fn view_function_dependencies(
    state: &SchemaState,
    functions: &[SqlQualifiedName],
) -> (BTreeSet<SchemaFunctionKey>, BTreeSet<SchemaFunctionKey>) {
    let mut candidates = BTreeSet::new();
    let mut dependencies = BTreeSet::new();
    for name in functions {
        let keys = function_keys(state, name, None);
        if let [key] = keys.as_slice() {
            if name.schema.is_some() {
                dependencies.insert(key.clone());
            }
        }
        candidates.extend(keys);
    }
    (candidates, dependencies)
}
