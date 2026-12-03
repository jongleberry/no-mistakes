use super::resolve;
use crate::schema_state::{
    SchemaCoverageCategory as Cat, SchemaProvenance, SchemaState, SqlQualifiedName,
    SqlSchemaAuxiliaryEvent as Event, SqlSchemaRelationObject as Change,
};
use sqlparser::ast::CommentObject;

mod named;
pub(super) use named::enum_reference;
mod relations;
mod views;
pub(super) use relations::{
    clone_partition_triggers, detach_partition_triggers, rename_local_column,
};
pub(super) use views::{cascade_relation_dependents, rename_relation_dependency};

pub(super) fn drop_column_dependents(
    state: &mut SchemaState,
    columns: &std::collections::BTreeMap<(String, String), std::collections::BTreeSet<String>>,
    at: &SchemaProvenance,
) {
    relations::drop_column_dependents(state, columns, at);
    views::column_dependents(state, columns, at);
}

pub(super) fn apply(state: &mut SchemaState, event: &Event, at: &SchemaProvenance) {
    match event {
        Event::CreateView(view) => views::create(state, view, at),
        Event::DropView {
            name,
            materialized,
            if_exists,
            cascade,
        } => {
            views::drop(state, name, *materialized, *if_exists, *cascade, at);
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
    let unqualified = |name: &SqlQualifiedName| name.schema.is_none();
    match event {
        Event::CreateView(view) => {
            unqualified(&view.name)
                || view
                    .relations
                    .iter()
                    .chain(&view.functions)
                    .any(unqualified)
        }
        Event::CreateFunction(function) => unqualified(&function.target.name),
        Event::DropFunction { target, .. } => unqualified(&target.name),
        Event::Relation { table, change, .. } => {
            unqualified(table)
                || matches!(change.as_ref(), Change::CreateTrigger(trigger) if
                unqualified(&trigger.function) || trigger.referenced_table.as_ref().is_some_and(unqualified))
        }
        Event::DropView { name, .. }
        | Event::CreateEnum { name, .. }
        | Event::AddEnumValue { name, .. }
        | Event::DropType { name, .. }
        | Event::Comment { name, .. } => unqualified(name),
    }
}

pub(super) fn affected_categories(event: &Event) -> Vec<Cat> {
    match event {
        Event::Relation { change, .. } => match change.as_ref() {
            Change::CreateTrigger(_)
            | Change::DropTrigger(_)
            | Change::TriggerMode { .. }
            | Change::CommentTrigger(..) => vec![Cat::Triggers],
            Change::CreatePolicy(_)
            | Change::AlterPolicy(..)
            | Change::DropPolicy(_)
            | Change::RowSecurity { .. }
            | Change::CommentPolicy(..) => vec![Cat::Rls],
        },
        Event::CreateView(_) | Event::DropView { .. } => vec![Cat::Columns, Cat::Indexes],
        Event::CreateEnum { .. } | Event::AddEnumValue { .. } => Vec::new(),
        Event::CreateFunction(_) => vec![Cat::Triggers],
        Event::DropFunction { .. } | Event::DropType { .. } => Cat::ALL.to_vec(),
        Event::Comment {
            object_type: CommentObject::Index,
            ..
        } => vec![Cat::Indexes],
        Event::Comment { .. } => vec![Cat::Columns],
    }
}
