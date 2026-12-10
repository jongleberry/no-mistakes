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
        super::binding::record_possible_destination(state, &key, (key.0.clone(), new.clone()));
        super::super::super::dependencies::invalidate_renamed_relation_expressions(
            state,
            key.clone(),
            at,
        );
        invalidate_targets(state, vec![key], at);
        resolve::apply_opaque(
            state,
            Some(name),
            &event.affected_categories(),
            "conditional ALTER VIEW statement may execute",
            at,
        );
    } else if !state.relations.contains_key(&(key.0.clone(), new.clone())) {
        super::super::super::alter::rename_relation(state, key, new, name.schema.is_some(), at);
    }
}

pub(in crate::schema_state::replay::auxiliary) fn set_schema(
    state: &mut SchemaState,
    event: &Event,
    at: &SchemaProvenance,
) {
    let Event::SetViewSchema {
        name,
        schema,
        materialized,
        if_exists,
        conditional,
    } = event
    else {
        unreachable!("only view schema moves are routed here");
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
    let new_key = (schema.clone(), key.1.clone());
    if *conditional {
        super::binding::record_possible_destination(state, &key, new_key);
        invalidate_targets(state, vec![key], at);
        resolve::apply_opaque(
            state,
            Some(name),
            &event.affected_categories(),
            "conditional ALTER VIEW statement may execute",
            at,
        );
    } else if !state.relations.contains_key(&new_key) {
        if let Some(mut relation) = state.relations.remove(&key) {
            relation.schema.clone_from(schema);
            state.relations.insert(new_key.clone(), relation);
            super::columns::rename_relation_dependency(state, &key, &new_key, at);
        }
    }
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
        _ => invalidate_targets(state, targets, at),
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
        view.regclass_dependencies.clear();
        view.row_type_dependencies.clear();
        view.direct_columns = None;
        view.function_dependencies.clear();
        view.function_candidates.clear();
        view.type_dependencies.clear();
        view.type_candidates.clear();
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
