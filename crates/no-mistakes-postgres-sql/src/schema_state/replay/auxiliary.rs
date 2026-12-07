use super::resolve;
use crate::schema_state::{
    SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreateFunction,
};
use sqlparser::ast::CommentObject;
use std::collections::{BTreeMap, BTreeSet};

mod named;
pub(super) use named::{enum_key, type_uses_search_path};
mod routine_rename;
mod type_references;
mod uncertain;
pub(super) use uncertain::invalidate_skipped_mutation;

pub(super) fn drop_column_dependents(
    state: &mut SchemaState,
    columns: &BTreeMap<(String, String), BTreeSet<String>>,
    unproven: &BTreeSet<(String, String)>,
    at: &SchemaProvenance,
) {
    let possible = columns
        .keys()
        .chain(unproven)
        .cloned()
        .collect::<BTreeSet<_>>();
    if !possible.is_empty() {
        named::invalidate_relation_cascade(state, &possible, at);
    }
}

pub(super) fn drop_relation_dependents(
    state: &mut SchemaState,
    dropped: &[(String, String)],
    at: &SchemaProvenance,
) {
    let deleted: BTreeSet<_> = dropped.iter().cloned().collect();
    if !deleted.is_empty() {
        super::dependencies::invalidate_dropped_relation_expressions(
            state,
            deleted.iter().cloned(),
            at,
        );
        named::cascade_relations(state, &deleted, at);
    }
}

pub(super) fn rename_relation_dependency(
    state: &mut SchemaState,
    old: &(String, String),
    new: &(String, String),
) {
    named::rename_relation(state, old, new);
}

pub(super) fn apply(state: &mut SchemaState, event: &Event, at: &SchemaProvenance) {
    match event {
        Event::RenameFunction {
            target,
            new,
            conditional,
        } => routine_rename::apply(state, target, new, *conditional, true, at),
        Event::ConditionalEnumMutation { .. } | Event::ConditionalRoutineMutation { .. } => {
            uncertain::invalidate_named_mutation(state, event, true, at);
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "conditional schema statement may execute",
                at,
            );
        }
        event => named::apply(state, event, at),
    }
}

pub(super) fn depends_on_search_path(event: &Event) -> bool {
    use super::scope::unqualified;

    match event {
        Event::CreateFunction(SqlSchemaCreateFunction {
            target,
            argument_and_result_types,
            body_types,
            body_calls,
            body_relations,
            ..
        }) => {
            unqualified(&target.name)
                || argument_and_result_types
                    .iter()
                    .chain(body_types)
                    .any(|ty| named::type_uses_search_path(ty))
                || body_relations.iter().any(unqualified)
                || body_calls.iter().any(routine_depends_on_search_path)
        }
        Event::DropFunction { target, .. }
        | Event::RenameFunction { target, .. }
        | Event::ConditionalRoutineMutation { target, .. } => {
            routine_depends_on_search_path(target)
        }
        Event::Comment {
            name,
            object_type: CommentObject::Function,
            argument_types,
            ..
        } => unqualified(name) || arguments_use_search_path(argument_types.as_deref()),
        Event::CreateEnum { name, .. }
        | Event::AddEnumValue { name, .. }
        | Event::RenameEnumValue { name, .. }
        | Event::DropType { name, .. }
        | Event::ConditionalEnumMutation { name, .. }
        | Event::Comment { name, .. } => unqualified(name),
    }
}

fn routine_depends_on_search_path(target: &crate::schema_state::SqlSchemaFunctionRef) -> bool {
    super::scope::unqualified(&target.name)
        || arguments_use_search_path(target.argument_types.as_deref())
}

fn arguments_use_search_path(argument_types: Option<&[String]>) -> bool {
    argument_types
        .unwrap_or_default()
        .iter()
        .any(|ty| named::type_uses_search_path(ty))
}
