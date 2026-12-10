use super::resolve;
use crate::schema_state::{
    SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreateFunction,
};
use sqlparser::ast::CommentObject;
use std::collections::{BTreeMap, BTreeSet};
mod named;
pub(super) use named::{enum_key, type_uses_search_path};
mod relations;
mod routine_gaps;
pub(super) use routine_gaps::record_opaque_routine;
mod routine_rename;
mod type_references;
pub(super) use type_references::invalidate_view_candidates;
pub(super) use views::invalidate_possible_removals;
mod uncertain;
mod views;
pub(super) use relations::{
    clone_partition_triggers, detach_partition_triggers, rename_local_column,
};
pub(super) use uncertain::invalidate_skipped_mutation;
pub(super) use views::{
    cascade_relation_dependents,
    invalidate_possible_removals as invalidate_possible_relation_removals,
    rename_column_dependency, rename_relation_dependency,
};

pub(super) fn drop_column_dependents(
    state: &mut SchemaState,
    columns: &BTreeMap<(String, String), BTreeSet<String>>,
    unproven: &BTreeSet<(String, String)>,
    at: &SchemaProvenance,
) {
    relations::drop_column_dependents(state, columns, at);
    views::column_dependents(state, columns, at);
    let possible = columns
        .keys()
        .chain(unproven)
        .cloned()
        .collect::<BTreeSet<_>>();
    if !possible.is_empty() {
        named::invalidate_relation_cascade(state, &possible, at);
    }
}

pub(super) fn apply(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
    top_level: bool,
) {
    match event {
        Event::CreateView(view) if view.conditional => {
            conditional_view(state, event, &view.name, at)
        }
        Event::CreateView(view) => views::create(state, view, at),
        Event::RenameFunction {
            target,
            new,
            conditional,
        } => routine_rename::apply(state, target, new, *conditional, true, at),
        Event::RenameView { .. } => views::rename(state, event, at),
        Event::SetViewSchema { .. } => views::set_schema(state, event, at),
        Event::DropView {
            name,
            conditional: true,
            ..
        } => conditional_view(state, event, name, at),
        Event::DropView {
            name,
            materialized,
            if_exists,
            cascade,
            handler_free,
            ..
        } => {
            views::drop(
                state,
                name,
                *materialized,
                *if_exists,
                *cascade,
                at,
                top_level || *handler_free,
            );
        }
        Event::ConditionalEnumMutation { .. } | Event::ConditionalRoutineMutation { .. } => {
            let routine_scope = routine_gaps::opaque_routine_scope(state, event, true);
            uncertain::invalidate_named_mutation(state, event, true, at);
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "conditional schema statement may execute",
                at,
            );
            state.enum_label_only_gaps += usize::from(event.changes_only_enum_labels());
            routine_gaps::record_scope(state, routine_scope);
        }
        Event::Relation {
            table,
            if_exists,
            only,
            change,
        } => {
            relations::apply(state, table, *if_exists, *only, change, at);
        }
        Event::Comment {
            name,
            object_type: CommentObject::View | CommentObject::MaterializedView,
            comment,
            ..
        } => {
            if let Some(view) = resolve::existing_mut(state, name) {
                if view.view.is_some() {
                    view.comment.clone_from(comment);
                    view.comment_provenance = Some(at.clone());
                }
            }
        }
        event => named::apply(state, event, at),
    }
}

fn conditional_view(
    state: &mut SchemaState,
    event: &Event,
    name: &crate::schema_state::SqlQualifiedName,
    at: &SchemaProvenance,
) {
    views::invalidate_view_mutation(state, event, true, at);
    resolve::apply_opaque(
        state,
        Some(name),
        &event.affected_categories(),
        "conditional view statement may execute",
        at,
    );
}

pub(super) fn depends_on_search_path(event: &Event) -> bool {
    use super::scope::unqualified;

    match event {
        Event::CreateView(view) => {
            (!view.temporary && unqualified(&view.name))
                || view.relations.iter().any(unqualified)
                || view.functions.iter().any(routine_depends_on_search_path)
                || type_references::query_uses_search_path(&view.query)
                || views::regclass::uses_search_path(&view.query)
        }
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
        Event::Relation { table, change, .. } => std::iter::once(table)
            .chain(change.referenced_relations_and_functions())
            .any(unqualified),
        Event::Comment {
            name,
            object_type: CommentObject::Function,
            argument_types,
            ..
        } => unqualified(name) || arguments_use_search_path(argument_types.as_deref()),
        Event::DropView { name, .. }
        | Event::RenameView { name, .. }
        | Event::SetViewSchema { name, .. }
        | Event::CreateEnum { name, .. }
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
