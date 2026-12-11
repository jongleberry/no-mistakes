use super::{SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName};

pub(super) fn mark_ambiguous_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    kind: SchemaRelationKind,
    cascade: bool,
    retire: bool,
    at: &SchemaProvenance,
) -> bool {
    use super::super::super::possible_tables::{bindings, earlier_untracked_binding};
    let candidates = bindings(state, name);
    if candidates.len() < 2 {
        return false;
    }
    let first = &candidates[0];
    let drop_first = state
        .relations
        .get(first)
        .is_some_and(|relation| relation.kind == kind)
        && !earlier_untracked_binding(state, &first.0, &name.name);
    let mut remaining = candidates.into_iter();
    if drop_first {
        let first = remaining.next().expect("first candidate was present");
        if retire {
            retire_view_binding(state, &first, kind);
        }
        state.relations.remove(&first);
        if cascade {
            super::cascade_relation_dependents(state, &[first], at);
        }
    }
    let views = remaining
        .filter(|key| {
            state
                .relations
                .get(key)
                .is_some_and(|relation| relation.kind == kind)
        })
        .collect::<Vec<_>>();
    super::invalidate_possible_removals(
        state,
        &views,
        cascade,
        "DROP VIEW may reach a later search-path binding",
        at,
    );
    true
}

pub(super) fn retire_single_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    resolved: Option<&(String, String)>,
    kind: SchemaRelationKind,
) {
    use super::super::super::possible_tables::earlier_untracked_binding;

    if let Some(schema) = &name.schema {
        retire_view_binding(state, &(schema.clone(), name.name.clone()), kind);
    } else if let Some(key) =
        resolved.filter(|key| !earlier_untracked_binding(state, &key.0, &key.1))
    {
        retire_view_binding(state, key, kind);
    }
}

fn retire_view_binding(state: &mut SchemaState, key: &(String, String), kind: SchemaRelationKind) {
    let retained = state.relations.get(key);
    let possible = state.possible_tables.contains_key(key);
    let possible_kinds = state.possible_creation_kinds.get(key).map(Vec::as_slice);
    if (retained.is_some() || possible)
        && retained.is_none_or(|relation| relation.kind == kind)
        && (!possible || possible_kinds == Some(&[kind]))
    {
        state.possible_tables.remove(key);
        state.possible_creation_kinds.remove(key);
        state.possible_moved_indexes.remove(key);
        state.retain_opaque_statements(|gap| gap.target.as_ref() != Some(key));
    }
}

pub(super) fn retire_replaced_view_definition(
    state: &mut SchemaState,
    create: &crate::schema_state::SqlSchemaCreateView,
    key: &(String, String),
) {
    use crate::schema_state::SchemaCoverageCategory as Cat;

    if create.replace
        && create.name.schema.is_some()
        && state.possible_creation_kinds.get(key).map(Vec::as_slice)
            == Some(&[SchemaRelationKind::View])
        && state.possible_tables.remove(key).is_some()
    {
        state.possible_creation_kinds.remove(key);
        state.retain_opaque_statements(|gap| {
            gap.target.as_ref() != Some(key)
                || gap
                    .categories
                    .iter()
                    .any(|cat| !matches!(cat, Cat::Columns | Cat::Indexes))
        });
    }
}
