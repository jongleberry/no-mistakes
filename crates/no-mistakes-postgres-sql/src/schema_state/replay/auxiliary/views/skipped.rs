use super::dependents::dependent_view_keys;
use super::schema_move::record_unresolved_destination;
use super::{resolve, view_kind, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event};

pub(super) mod identity;

pub(in crate::schema_state::replay::auxiliary) fn rename(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    let Event::RenameView {
        name,
        new,
        materialized,
        if_exists,
        conditional,
    } = event
    else {
        unreachable!("only view renames are routed here");
    };
    let key = resolve::relation_key(state, name)
        .filter(|key| state.relations[key].kind == view_kind(*materialized));
    let Some(key) = key else {
        if !if_exists {
            resolve::poison_all_defined(
                state,
                &event.affected_categories(),
                "ALTER VIEW target cannot be resolved statically",
                at,
            );
        }
        return;
    };
    if *conditional {
        let destination = crate::schema_state::SqlQualifiedName {
            schema: Some(key.0.clone()),
            name: new.clone(),
        };
        super::binding::record_possible_destination(
            state,
            &key,
            (key.0.clone(), new.clone()),
            view_kind(*materialized),
        );
        let categories = event.affected_categories();
        let reason = "conditional ALTER VIEW statement may execute";
        resolve::apply_scoped_opaque(state, &destination, &categories, reason, at);
        super::super::super::dependencies::invalidate_renamed_relation_expressions(
            state,
            key.clone(),
            at,
        );
        identity::record_rename(state, &key, new);
        identity::invalidate(state, vec![key], at);
        resolve::apply_opaque(state, Some(name), &categories, reason, at);
    } else if !state.relations.contains_key(&(key.0.clone(), new.clone())) {
        super::super::super::alter::rename_relation(state, key, new, name.schema.is_some(), at);
    }
}

pub(in crate::schema_state::replay::auxiliary) use super::schema_move::set_schema;

pub(in crate::schema_state::replay::auxiliary) fn conditional_view(
    state: &mut SchemaState,
    event: &Event,
    name: &super::SqlQualifiedName,
    at: &SchemaProvenance,
) {
    invalidate_view_mutation(state, event, true, at);
    let categories = event.affected_categories();
    let reason = "conditional view statement may execute";
    if let Some(schema) = &name.schema {
        let key = (schema.clone(), name.name.clone());
        if let Event::CreateView(view) = event {
            super::super::super::apply_table::invalidate_dropped_name(
                state,
                Some(schema),
                &name.name,
            );
            state.record_possible_creation_kind(key.clone(), view_kind(view.materialized));
            state.possible_tables.entry(key).or_default();
            resolve::apply_scoped_opaque(state, name, &categories, reason, at);
            return;
        }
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
        Event::CreateView(view) if view.replace => (&view.name, view_kind(view.materialized)),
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
    let affected = dependent_view_keys(state, &targets);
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
