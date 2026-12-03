use super::dependents::dependent_view_keys;
use super::{resolve, view_kind, RelationKey};
use crate::schema_state::{SchemaProvenance, SchemaState, SqlSchemaAuxiliaryEvent as Event};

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
        invalidate_targets(state, vec![key], true, at);
        resolve::apply_opaque(
            state,
            Some(name),
            &event.affected_categories(),
            "conditional ALTER VIEW statement may execute",
            at,
        );
    } else if !state.relations.contains_key(&(key.0.clone(), new.clone())) {
        super::super::super::alter::rename_relation(state, key, new, at);
    }
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_view_mutation(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    let (name, kind, include_dependents) = match event {
        Event::DropView {
            name,
            materialized,
            cascade,
            ..
        } => (name, view_kind(*materialized), *cascade),
        Event::RenameView {
            name, materialized, ..
        } => (name, view_kind(*materialized), true),
        Event::CreateView(view) if view.replace => (&view.name, view_kind(view.materialized), true),
        _ => return,
    };
    let targets: Vec<RelationKey> = state
        .relations
        .iter()
        .filter(|((schema, relation), rel)| {
            name.name == *relation
                && name
                    .schema
                    .as_ref()
                    .is_none_or(|selected| selected == schema)
                && rel.kind == kind
        })
        .map(|(key, _)| key.clone())
        .collect();
    match event {
        Event::DropView { .. } => super::dependents::invalidate_possible_removals(
            state,
            &targets,
            include_dependents,
            "DROP VIEW target has an unresolved search_path",
            at,
        ),
        Event::CreateView(_) => {
            forget_replacement_dependencies(state, &targets);
            invalidate_targets(state, targets, include_dependents, at);
        }
        _ => invalidate_targets(state, targets, include_dependents, at),
    }
}

fn forget_replacement_dependencies(state: &mut SchemaState, targets: &[RelationKey]) {
    for key in targets {
        if let Some(view) = state
            .relations
            .get_mut(key)
            .and_then(|rel| rel.view.as_mut())
        {
            view.dependencies_complete = false;
            view.dependencies.clear();
            view.regclass_dependencies.clear();
            view.direct_columns = None;
            view.function_dependencies.clear();
            view.function_candidates.clear();
            view.type_dependencies.clear();
            view.type_candidates.clear();
        }
    }
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_targets(
    state: &mut SchemaState,
    targets: Vec<RelationKey>,
    include_dependents: bool,
    at: &SchemaProvenance,
) {
    if targets.is_empty() {
        return;
    }
    let affected = if include_dependents {
        let views = dependent_view_keys(state, &targets);
        super::super::relations::invalidate_policy_relation_references(state, &views, at);
        views
    } else {
        targets.into_iter().collect()
    };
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
