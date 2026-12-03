use crate::schema_state::{SchemaFunctionKey, SchemaProvenance, SchemaState};

pub(super) fn drop_function(
    state: &mut SchemaState,
    key: &SchemaFunctionKey,
    introduced_at: Option<&SchemaProvenance>,
    at: &SchemaProvenance,
) {
    super::super::expression_dependents::drop_function(state, key, introduced_at, at);
    let mut dropped = Vec::new();
    let mut uncertain = Vec::new();
    for (relation, view) in state
        .relations
        .iter_mut()
        .filter_map(|(key, rel)| rel.view.as_mut().map(|view| (key, view)))
    {
        if introduced_at.is_some() && view.function_dependencies.contains(key) {
            dropped.push(relation.clone());
        } else if view.function_dependencies.contains(key) || view.function_candidates.contains(key)
        {
            view.dependencies_complete = false;
            uncertain.push(relation.clone());
        }
    }
    super::super::super::views::invalidate_targets(state, uncertain, true, at);
    super::super::super::views::cascade_relation_dependents(state, &dropped, at);
}
