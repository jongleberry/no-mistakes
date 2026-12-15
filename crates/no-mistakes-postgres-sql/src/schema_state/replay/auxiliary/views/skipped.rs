use super::dependents::dependent_view_keys;
use super::schema_move::record_unresolved_destination;
use super::{resolve, view_kind, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event};

pub(super) mod identity;

pub(in crate::schema_state::replay::auxiliary) use super::schema_move::set_schema;

pub(in crate::schema_state::replay::auxiliary) fn conditional_view(
    state: &mut SchemaState,
    event: &Event,
    name: &super::SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let categories = event.affected_categories();
    let reason = "conditional view statement may execute";
    if let Event::CreateView(view) = event {
        let target = super::binding::conditional_creation_schema(state, view).map(|schema| {
            super::SqlQualifiedName {
                schema: Some(schema.to_owned()),
                name: name.name.clone(),
            }
        });
        invalidate_view_mutation(state, event, true, target.as_ref(), at);
        // An unknown creation schema can reuse a vacated name anywhere on the path.
        super::super::super::apply_table::invalidate_dropped_name(
            state,
            target.as_ref().and_then(|target| target.schema.as_deref()),
            &name.name,
        );
        if let Some(target) = target {
            let schema = target.schema.as_ref().expect("qualified creation target");
            let key = (schema.clone(), target.name.clone());
            state.record_possible_creation_kind(key.clone(), view_kind(view.materialized));
            state.possible_tables.entry(key).or_default();
            resolve::apply_scoped_opaque(state, &target, &categories, reason, at);
        } else {
            resolve::apply_opaque(state, Some(name), &categories, reason, at);
        }
        return;
    }
    if let Event::DropView {
        cascade: true,
        materialized,
        ..
    } = event
    {
        if let Some(schema) = &name.schema {
            let key = (schema.clone(), name.name.clone());
            if let Some(view) = state
                .relations
                .get_mut(&key)
                .filter(|relation| relation.kind == view_kind(*materialized))
                .and_then(|relation| relation.view.as_mut())
                .filter(|view| view.has_proven_presence() && !view.identity_uncertain)
            {
                view.cascade_step = at.replay_step;
            }
        }
    }
    invalidate_view_mutation(state, event, true, None, at);
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        if matches!(event, Event::DropView { cascade: false, materialized, .. }
            if state.possible_creation_kinds.get(&key).is_some_and(|kinds| kinds.contains(&view_kind(*materialized))))
        {
            resolve::apply_scoped_opaque(state, name, &categories, reason, at);
            return;
        }
    }
    resolve::apply_opaque(state, Some(name), &categories, reason, at);
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_view_mutation(
    state: &mut SchemaState,
    event: &Event,
    known_path: bool,
    creation_target: Option<&super::SqlQualifiedName>,
    at: &SchemaProvenance,
) {
    let (name, kind) = match event {
        Event::DropView {
            name, materialized, ..
        } => (name, view_kind(*materialized)),
        Event::RenameView {
            name, materialized, ..
        } => (name, view_kind(*materialized)),
        Event::SetViewSchema {
            name,
            schema,
            materialized,
            ..
        } => {
            record_unresolved_destination(state, schema, &name.name, *materialized);
            (name, view_kind(*materialized))
        }
        Event::CreateView(view) if view.replace => (
            creation_target.unwrap_or(&view.name),
            view_kind(view.materialized),
        ),
        _ => return,
    };
    let known_key = known_path
        .then(|| resolve::relation_key(state, name))
        .flatten();
    let targets: Vec<RelationKey> = state
        .relations
        .iter()
        .filter(|((schema, relation), rel)| {
            (!known_path
                || known_key
                    .as_ref()
                    .is_some_and(|key| (&key.0, &key.1) == (schema, relation)))
                && name.name == *relation
                && name
                    .schema
                    .as_ref()
                    .is_none_or(|selected| selected == schema)
                && rel.kind == kind
        })
        .map(|(key, _)| key.clone())
        .collect();
    match event {
        Event::DropView { cascade, .. } => super::dependents::invalidate_possible_removals(
            state,
            &targets,
            *cascade,
            "DROP VIEW may remove the view",
            at,
        ),
        Event::CreateView(_) => {
            forget_replacement_dependencies(state, &targets);
            invalidate_targets(state, targets, at);
        }
        _ => identity::invalidate(state, targets, at),
    }
}

fn forget_replacement_dependencies(state: &mut SchemaState, targets: &[RelationKey]) {
    for key in targets {
        let view = state
            .relations
            .get_mut(key)
            .and_then(|rel| rel.view.as_mut())
            .expect("matched view");
        view.dependencies_complete = false;
        view.dependencies.clear();
        view.conditional_renames.clear();
        view.regclass_dependencies.clear();
        view.row_type_dependencies.clear();
        view.direct_columns = None;
        view.function_dependencies.clear();
        view.function_candidates.clear();
        view.type_dependencies.clear();
        view.type_candidates.clear();
        view.type_candidate_search_path = None;
    }
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_targets(
    state: &mut SchemaState,
    targets: Vec<RelationKey>,
    at: &SchemaProvenance,
) {
    if targets.is_empty() {
        return;
    }
    let affected = dependent_view_keys(state, &targets, false);
    super::super::relations::invalidate_policy_relation_references(state, &affected, at);
    for key in affected {
        if let Some(view) = state
            .relations
            .get_mut(&key)
            .and_then(|rel| rel.view.as_mut())
        {
            view.definition_stale = true;
        }
    }
}
