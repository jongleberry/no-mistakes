mod retry;
use super::super::super::possible_tables::{bindings, earlier_untracked_binding};
use super::{
    cascade_relation_dependents, resolve, view_kind, Cat, SchemaProvenance, SchemaRelationKind,
    SchemaState, SqlQualifiedName,
};

pub(super) fn mark_ambiguous_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    kind: SchemaRelationKind,
    cascade: bool,
    can_retire_binding: bool,
    at: &SchemaProvenance,
) -> bool {
    let retire = can_retire_binding && !cascade;
    let candidates = bindings(state, name);
    let Some(first) = candidates.first() else {
        return false;
    };
    let reaches_first = !earlier_untracked_binding(state, &first.0, &name.name);
    if candidates.len() == 1 {
        if retire && reaches_first {
            retire_view_binding(state, first, kind);
        }
        return false;
    }
    let drop_first = reaches_first
        && state.relations.get(first).map_or_else(
            || retire && possible_kind_matches(state, first, kind),
            |relation| relation.kind == kind,
        );
    let mut remaining = candidates.into_iter();
    if drop_first {
        let first = remaining.next().expect("first candidate was present");
        if retire {
            retire_view_binding(state, &first, kind);
        }
        drop_binding(state, first, cascade, can_retire_binding, at);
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

pub(super) fn retire_qualified_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    kind: SchemaRelationKind,
) {
    if let Some(schema) = &name.schema {
        retire_view_binding(state, &(schema.clone(), name.name.clone()), kind);
    }
}

fn possible_kind_matches(
    state: &SchemaState,
    key: &(String, String),
    kind: SchemaRelationKind,
) -> bool {
    state.possible_creation_kinds.get(key).map(Vec::as_slice) == Some(&[kind])
}

fn retire_view_binding(state: &mut SchemaState, key: &(String, String), kind: SchemaRelationKind) {
    let retained = state.relations.get(key);
    let possible = state.possible_tables.contains_key(key);
    if (retained.is_some() || possible)
        && retained.is_none_or(|relation| relation.kind == kind)
        && (!possible || possible_kind_matches(state, key, kind))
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

pub(in crate::schema_state::replay) fn drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    materialized: bool,
    if_exists: bool,
    cascade: bool,
    at: &SchemaProvenance,
    can_retire_possible_binding: bool,
) {
    let kind = view_kind(materialized);
    let retire = can_retire_possible_binding && !cascade;
    if retire {
        retire_qualified_drop(state, name, kind);
    }
    if name.schema.is_none()
        && mark_ambiguous_drop(state, name, kind, cascade, can_retire_possible_binding, at)
    {
        return;
    }
    let key = resolve::relation_key(state, name).filter(|key| state.relations[key].kind == kind);
    if let Some(key) = key {
        let proven_target =
            name.schema.is_some() || !earlier_untracked_binding(state, &key.0, &key.1);
        drop_binding(
            state,
            key,
            cascade,
            can_retire_possible_binding && proven_target,
            at,
        );
    } else if cascade && (!if_exists || state.has_relation_opacity()) {
        if if_exists && super::binding::vacated_name(state, name) {
            return;
        }
        resolve::poison_all_defined(
            state,
            &[Cat::Columns, Cat::Indexes, Cat::Triggers],
            "DROP VIEW CASCADE on an unknown target",
            at,
        );
        for view in state
            .relations
            .values_mut()
            .filter_map(|rel| rel.view.as_mut())
        {
            view.dependencies_complete = false;
        }
    }
}

fn drop_binding(
    state: &mut SchemaState,
    key: (String, String),
    cascade: bool,
    can_retire_binding: bool,
    at: &SchemaProvenance,
) {
    let proven_root = can_retire_binding
        && state
            .relations
            .get(&key)
            .and_then(|relation| relation.view.as_ref())
            .is_some_and(|view| {
                view.has_proven_presence() || retry::already_cascaded(state, &key, view)
            });
    if cascade && !proven_root {
        super::invalidate_possible_removals(
            state,
            std::slice::from_ref(&key),
            true,
            "DROP VIEW CASCADE may leave dependents intact",
            at,
        );
        if !can_retire_binding {
            return;
        }
    }
    if can_retire_binding && !state.possible_tables.contains_key(&key) {
        state.retain_opaque_statements(|gap| gap.target.as_ref() != Some(&key));
    }
    if cascade && proven_root {
        cascade_relation_dependents(state, &[key], at, true);
    } else {
        state.forget_competing_indexes(&key);
        state.relations.remove(&key);
        state.sync_relation_namespace(&key);
    }
}
