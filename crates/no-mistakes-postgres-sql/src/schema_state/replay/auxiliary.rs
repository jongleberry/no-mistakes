use super::resolve;
use crate::schema_state::{
    SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreateFunction,
};
use sqlparser::ast::CommentObject;
use std::collections::{BTreeMap, BTreeSet};
mod named;
pub(super) use named::type_uses_search_path;
mod domains;
pub(super) use domains::cascade_relation_bases;
mod relations;
mod routine_gaps;
pub(super) use routine_gaps::{record_failed_routine_declaration, record_opaque_routine};
mod routine_path;
mod routine_rename;
use routine_path::{arguments_use_search_path, routine_depends_on_search_path};
mod type_columns;
mod type_references;
pub(super) use type_references::invalidate_view_candidates;
mod uncertain;
mod views;
pub(super) use relations::{
    clone_partition_triggers, detach_partition_triggers, rename_local_column,
};
pub(super) use uncertain::invalidate_skipped_mutation;
pub(super) use views::rename_output;
pub(super) use views::{
    cascade_relation_dependents, invalidate_possible_removals,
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
    views::column_dependents(state, columns, true, at);
    let possible = columns
        .keys()
        .chain(unproven)
        .cloned()
        .collect::<BTreeSet<_>>();
    if !possible.is_empty() {
        named::invalidate_relation_cascade(state, &possible, at);
    }
}

pub(super) fn record_enum_gap(state: &mut SchemaState, event: &Event) {
    state.enum_creation_gaps += usize::from(matches!(event, Event::ConditionalEnumCreation { .. }));
    state.enum_label_only_gaps += usize::from(event.changes_only_enum_labels());
}

pub(super) fn apply(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
    top_level: bool,
    known_path: bool,
) {
    match event {
        Event::CreateDomain {
            name,
            base,
            base_type,
        } => domains::create(state, name, base.as_ref(), base_type),
        Event::DropDomain {
            name,
            cascade,
            conditional,
        } => domains::drop(state, name, *cascade, *conditional, at),
        Event::CreateView(view) if view.conditional => {
            views::conditional_view(state, event, &view.name, at)
        }
        Event::CreateView(view) => views::create(state, view, at, known_path),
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
        } => views::conditional_view(state, event, name, at),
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
        Event::ConditionalEnumCreation { .. }
        | Event::ConditionalEnumMutation { .. }
        | Event::ConditionalRoutineMutation { .. } => {
            let routine_scope = routine_gaps::opaque_routine_scope(state, event, true);
            uncertain::invalidate_named_mutation(state, event, true, at);
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "conditional schema statement may execute",
                at,
            );
            record_enum_gap(state, event);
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
            signature_type_names,
            body_type_names,
            body_calls,
            body_relations,
            ..
        }) => {
            unqualified(&target.name)
                || signature_type_names
                    .iter()
                    .flatten()
                    .chain(body_type_names)
                    .any(unqualified)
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
        Event::CreateDomain { name, base, .. } => {
            unqualified(name) || base.as_ref().is_some_and(unqualified)
        }
        Event::DropDomain { name, .. }
        | Event::DropView { name, .. }
        | Event::RenameView { name, .. }
        | Event::SetViewSchema { name, .. }
        | Event::CreateUnmodeledType { name }
        | Event::CreateEnum { name, .. }
        | Event::ConditionalEnumCreation { name }
        | Event::AddEnumValue { name, .. }
        | Event::RenameEnumValue { name, .. }
        | Event::DropType { name, .. }
        | Event::ConditionalEnumMutation { name, .. }
        | Event::Comment { name, .. } => unqualified(name),
    }
}
