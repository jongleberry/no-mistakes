use super::{
    resolve, BTreeMap, BTreeSet, Cat, RelationKey, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn cascade_relation_dependents(
    state: &mut SchemaState,
    roots: &[RelationKey],
    at: &SchemaProvenance,
) {
    let uncertain: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, rel)| {
            rel.view
                .as_ref()
                .is_some_and(|view| !view.dependencies_complete)
        })
        .map(|(key, _)| key.clone())
        .collect();
    let deleted = dependent_view_keys(state, roots);
    for key in &deleted {
        state.relations.remove(key);
    }
    super::super::super::dependencies::invalidate_dropped_relation_expressions(
        state,
        deleted.iter().cloned(),
        at,
    );
    super::super::relations::invalidate_policy_relation_references(state, &deleted, at);
    for rel in state.relations.values_mut() {
        rel.triggers.retain(|_, trigger| {
            trigger
                .referenced_table
                .as_ref()
                .is_none_or(|key| !deleted.contains(key))
        });
    }
    for (schema, name) in uncertain {
        if !deleted.contains(&(schema.clone(), name.clone())) {
            resolve::apply_opaque(
                state,
                Some(&SqlQualifiedName {
                    schema: Some(schema),
                    name,
                }),
                &[Cat::Columns, Cat::Indexes, Cat::Triggers],
                "view has unresolved cascade dependencies",
                at,
            );
        }
    }
    super::named::cascade_relations(state, &deleted, at);
}

pub(super) fn dependent_view_keys(
    state: &SchemaState,
    roots: &[RelationKey],
) -> BTreeSet<RelationKey> {
    let mut by_dependency = BTreeMap::<_, Vec<_>>::new();
    for (key, view) in state
        .relations
        .iter()
        .filter_map(|(key, rel)| rel.view.as_ref().map(|view| (key, view)))
    {
        for dependency in view.dependencies.iter().chain(&view.regclass_dependencies) {
            by_dependency
                .entry(dependency.clone())
                .or_default()
                .push(key.clone());
        }
    }
    let mut visited = BTreeSet::new();
    let mut queue = roots.to_vec();
    while let Some(key) = queue.pop() {
        if visited.insert(key.clone()) {
            if let Some(children) = by_dependency.remove(&key) {
                queue.extend(children);
            }
        }
    }
    visited
}
