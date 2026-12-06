use super::{Cat, RelationKey, SchemaProvenance, SchemaState};

pub(super) fn mark_unmodeled_nullability(
    state: &mut SchemaState,
    key: &RelationKey,
    only: bool,
    provenance: &SchemaProvenance,
) {
    let relation = &state.relations[key];
    let may_drop_not_null = relation.columns.iter().any(|column| {
        !column.nullable
            && column.identity.is_none()
            && !relation
                .primary_key
                .as_ref()
                .is_some_and(|primary| primary.columns.contains(&column.name))
    });
    if may_drop_not_null {
        for target in super::super::mutation_targets(state, key.clone(), only) {
            let relation = state
                .relations
                .get_mut(&target)
                .expect("known mutation target");
            relation.coverage.mark_unknown(
                Cat::Columns,
                "DROP CONSTRAINT can remove an unmodeled NOT NULL constraint",
                provenance,
            );
        }
    }
}
