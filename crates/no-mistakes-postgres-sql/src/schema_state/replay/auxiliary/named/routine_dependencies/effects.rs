use super::super::super::views;
use crate::schema_state::{SchemaFunctionKey, SchemaProvenance, SchemaState};

pub(super) fn drop_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    introduced_at: Option<&SchemaProvenance>,
    at: &SchemaProvenance,
) {
    super::super::expression_dependents::drop_function(state, key, introduced_at, at);
    let target = crate::schema_state::SqlQualifiedName {
        schema: Some(key.schema.clone()),
        name: key.name.clone(),
    };
    let mut dropped = Vec::new();
    let mut uncertain = Vec::new();
    for (relation, view) in state
        .relations
        .iter_mut()
        .filter_map(|(key, rel)| rel.view.as_mut().map(|view| (key, view)))
    {
        if introduced_at.is_some() && view.function_dependencies.contains(key) {
            dropped.push(relation.clone());
        } else if view.function_dependencies.contains(key)
            || view.function_candidates.contains(key)
            || view
                .function_call_candidates
                .iter()
                .any(|name| matches_name(name, &target))
        {
            view.dependencies_complete = false;
            uncertain.push(relation.clone());
        }
    }
    views::invalidate_possible_removals(
        state,
        &uncertain,
        true,
        "DROP FUNCTION CASCADE may remove the view",
        at,
    );
    views::cascade_relation_dependents(state, &dropped, at);
}

pub(super) fn invalidate_view_calls(
    state: &mut SchemaState,
    name: &crate::schema_state::SqlQualifiedName,
    at: &SchemaProvenance,
) {
    let roots: Vec<_> = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            let view = relation.view.as_ref()?;
            view.function_call_candidates
                .iter()
                .any(|candidate| matches_name(candidate, name))
                .then(|| key.clone())
        })
        .collect();
    views::invalidate_possible_removals(
        state,
        &roots,
        true,
        "DROP FUNCTION CASCADE may remove the view",
        at,
    );
}

fn matches_name(
    candidate: &crate::schema_state::SqlQualifiedName,
    target: &crate::schema_state::SqlQualifiedName,
) -> bool {
    candidate.name == target.name
        && (candidate.schema.is_none()
            || target.schema.is_none()
            || candidate.schema == target.schema)
}
