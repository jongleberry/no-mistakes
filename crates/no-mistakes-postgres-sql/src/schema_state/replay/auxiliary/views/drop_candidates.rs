use super::{SchemaProvenance, SchemaRelationKind, SchemaState, SqlQualifiedName};

pub(super) fn mark_ambiguous_drop(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    kind: SchemaRelationKind,
    cascade: bool,
    at: &SchemaProvenance,
) -> bool {
    let candidates = super::super::super::possible_tables::bindings(state, name);
    if candidates.len() < 2 {
        return false;
    }
    let views = candidates
        .into_iter()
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
