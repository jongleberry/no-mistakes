use super::{SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName};

pub(super) fn mark_ambiguous_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    kind: SchemaRelationKind,
    cascade: bool,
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
