use super::resolve;
use crate::schema_state::{
    SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreateFunction,
};
use sqlparser::ast::CommentObject;

mod named;
pub(super) use named::{enum_reference, type_uses_search_path};
mod relations;
mod type_references;
mod views;
pub(super) use relations::{
    clone_partition_triggers, detach_partition_triggers, rename_local_column,
};
pub(super) use views::{
    cascade_relation_dependents, rename_column_dependency, rename_relation_dependency,
};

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
        Event::RenameView { .. } => views::rename(state, event, at),
        Event::DropView {
            name,
            materialized,
            if_exists,
            cascade,
        } => {
            views::drop(state, name, *materialized, *if_exists, *cascade, at);
        }
        Event::ConditionalEnumMutation { name, .. } => {
            if let Some(key) = named::enum_key(state, name) {
                state
                    .enums
                    .get_mut(&key)
                    .expect("resolved enum")
                    .values_uncertain = true;
            }
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "conditional schema statement may execute",
                at,
            );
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
            std::iter::once(&view.name)
                .chain(&view.relations)
                .any(unqualified)
                || view.functions.iter().any(routine_depends_on_search_path)
        }
        Event::CreateFunction(SqlSchemaCreateFunction {
            target,
            argument_and_result_types,
            body_calls,
            body_relations,
            ..
        }) => {
            unqualified(&target.name)
                || argument_and_result_types
                    .iter()
                    .any(|ty| named::type_uses_search_path(ty))
                || body_relations.iter().any(unqualified)
                || body_calls.iter().any(routine_depends_on_search_path)
        }
        Event::DropFunction { target, .. } => routine_depends_on_search_path(target),
        Event::Relation { table, change, .. } => std::iter::once(table)
            .chain(change.referenced_relations_and_functions())
            .any(unqualified),
        Event::DropView { name, .. }
        | Event::RenameView { name, .. }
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
        || target
            .argument_types
            .iter()
            .flatten()
            .any(|ty| named::type_uses_search_path(ty))
}

pub(super) fn invalidate_enum_values(
    state: &mut SchemaState,
    kind: &crate::schema_state::SqlSchemaEventKind,
) {
    use crate::schema_state::SqlSchemaEventKind::Auxiliary;
    let Auxiliary(event) = kind else {
        return;
    };
    let (Event::AddEnumValue { name, .. }
    | Event::RenameEnumValue { name, .. }
    | Event::DropType { name, .. }
    | Event::ConditionalEnumMutation { name, .. }) = event.as_ref()
    else {
        return;
    };
    for ((schema, enum_name), item) in &mut state.enums {
        if enum_name == &name.name && name.schema.as_ref().is_none_or(|owner| owner == schema) {
            item.values_uncertain = true;
        }
    }
}

pub(super) fn invalidate_skipped_view_mutation(
    state: &mut SchemaState,
    kind: &crate::schema_state::SqlSchemaEventKind,
    at: &SchemaProvenance,
) {
    if let crate::schema_state::SqlSchemaEventKind::Auxiliary(event) = kind {
        views::invalidate_view_mutation(state, event, at);
    }
}

pub(super) fn invalidate_skipped_function_mutation(
    state: &mut SchemaState,
    kind: &crate::schema_state::SqlSchemaEventKind,
) {
    let crate::schema_state::SqlSchemaEventKind::Auxiliary(event) = kind else {
        return;
    };
    let (Event::DropFunction { target, .. }
    | Event::CreateFunction(SqlSchemaCreateFunction {
        target,
        replace: true,
        ..
    })) = event.as_ref()
    else {
        return;
    };
    for (key, function) in &mut state.functions {
        if key.name == target.name.name
            && target
                .name
                .schema
                .as_ref()
                .is_none_or(|owner| owner == &key.schema)
            && target.argument_types.as_ref().is_none_or(|types| {
                types.len() == key.argument_types.len()
                    && types.iter().zip(&key.argument_types).all(|(raw, bound)| {
                        raw == bound
                            || (named::type_uses_search_path(raw)
                                && crate::decoded_parts(raw).last()
                                    == crate::decoded_parts(bound).last())
                    })
            })
        {
            function.identity_uncertain = true;
        }
    }
}
