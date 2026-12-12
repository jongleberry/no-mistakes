use super::{
    resolve, BTreeMap, BTreeSet, Cat, RelationKey, SchemaProvenance, SchemaState, SqlQualifiedName,
};

pub(in crate::schema_state::replay) fn cascade_relation_dependents(
    state: &mut SchemaState,
    roots: &[RelationKey],
    at: &SchemaProvenance,
    proven_roots: bool,
) {
    cascade_relation_dependents_in(
        state,
        roots,
        at,
        &mut super::named::CascadeVisited::default(),
        proven_roots,
    );
}

pub(in crate::schema_state::replay::auxiliary) fn cascade_relation_dependents_in(
    state: &mut SchemaState,
    roots: &[RelationKey],
    at: &SchemaProvenance,
    visited: &mut super::named::CascadeVisited,
    proven_roots: bool,
) {
    if roots.is_empty() {
        return;
    }
    let deleted = dependent_view_keys(state, roots);
    let mut retired = if proven_roots {
        super::rename::retire_cascade_destinations(state, &deleted)
    } else {
        BTreeSet::new()
    };
    let mut row_types = BTreeSet::new();
    for key in &deleted {
        if let Some(relation) = state.relations.remove(key) {
            row_types.insert(key.clone());
            if relation.view.is_some() && proven_roots && !state.possible_tables.contains_key(key) {
                retired.insert(key.clone());
            }
        }
    }
    if !retired.is_empty() {
        state.retain_opaque_statements(|gap| {
            gap.target
                .as_ref()
                .is_none_or(|target| !retired.contains(target))
        });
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
    let deleted_names: BTreeSet<_> = deleted.iter().map(|(_, name)| name.as_str()).collect();
    let uncertain: Vec<_> = state
        .relations
        .iter()
        .filter_map(|(key, relation)| {
            relation
                .view
                .as_ref()
                .filter(|view| {
                    !view.dependencies_complete
                        || view.type_candidates.iter().any(|name| match &name.schema {
                            Some(schema) => deleted.contains(&(schema.clone(), name.name.clone())),
                            None => deleted_names.contains(name.name.as_str()),
                        })
                })
                .map(|_| key.clone())
        })
        .collect();
    super::named::cascade_relations_in(state, &deleted, at, visited);
    invalidate_possible_removals_in(
        state,
        &uncertain,
        true,
        "view has unresolved cascade dependencies",
        at,
        visited,
    );
    super::super::domains::cascade_relation_bases(state, &row_types, at);
}

pub(in crate::schema_state::replay) fn invalidate_possible_removals(
    state: &mut SchemaState,
    roots: &[RelationKey],
    cascade: bool,
    reason: &str,
    at: &SchemaProvenance,
) {
    invalidate_possible_removals_in(
        state,
        roots,
        cascade,
        reason,
        at,
        &mut super::named::CascadeVisited::default(),
    );
}

pub(in crate::schema_state::replay::auxiliary) fn invalidate_possible_removals_in(
    state: &mut SchemaState,
    roots: &[RelationKey],
    cascade: bool,
    reason: &str,
    at: &SchemaProvenance,
    visited: &mut super::named::CascadeVisited,
) {
    if roots.is_empty() {
        return;
    }
    let mut possible: BTreeSet<_> = if cascade {
        dependent_view_keys(state, roots)
    } else {
        roots.iter().cloned().collect()
    };
    possible.retain(|key| {
        state
            .relations
            .get(key)
            .is_some_and(|relation| relation.view.is_some())
            && visited.views.insert(key.clone())
    });
    if cascade {
        super::super::relations::invalidate_policy_relation_references(
            state,
            roots.iter().chain(&possible),
            at,
        );
    }
    for key in &possible {
        let was_proven = {
            let view = state
                .relations
                .get_mut(key)
                .and_then(|rel| rel.view.as_mut())
                .expect("existing view");
            let proven = view.has_proven_definition();
            view.possibly_removed = true;
            proven
        };
        resolve::apply_opaque(
            state,
            Some(&SqlQualifiedName {
                schema: Some(key.0.clone()),
                name: key.1.clone(),
            }),
            &[Cat::Columns, Cat::Indexes, Cat::Triggers],
            reason,
            at,
        );
        if was_proven {
            state
                .relations
                .get_mut(key)
                .expect("existing view")
                .coverage
                .force_unknown(Cat::Columns, reason, at);
        }
    }
    if cascade && !possible.is_empty() {
        super::named::invalidate_relation_cascade_in(state, &possible, at, visited);
    }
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
        for dependency in view
            .dependencies
            .iter()
            .chain(&view.regclass_dependencies)
            .chain(&view.row_type_dependencies)
        {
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
