use super::{Cat, RelationKey, SchemaProvenance, SchemaState};
use crate::schema_state::SchemaPrimaryKey;

pub(super) fn could_name_primary_key(primary: &SchemaPrimaryKey, name: &str) -> bool {
    primary.uncertain_name_base.as_deref().is_some_and(|base| {
        primary.possible_names.as_ref().map_or_else(
            || super::super::super::names::could_name_generated_primary_key(base, name),
            |candidates| candidates.contains(name),
        )
    })
}

pub(super) fn withhold_ambiguous_primary_drop(
    state: &mut SchemaState,
    key: &RelationKey,
    name: &str,
    cascade: bool,
    provenance: &SchemaProvenance,
) -> bool {
    let relation = state
        .relations
        .get_mut(key)
        .expect("existing mutation target");
    if !relation
        .primary_key
        .as_ref()
        .is_some_and(|primary| could_name_primary_key(primary, name))
        || relation.check_constraints.contains_key(name)
        || relation.foreign_keys.contains_key(name)
        || relation.unique_constraints.contains_key(name)
    {
        return false;
    }
    let reason = "DROP CONSTRAINT may match a primary key with an uncertain generated name";
    relation
        .coverage
        .mark_unknown(Cat::Constraints, reason, provenance);
    if cascade {
        super::super::super::dependencies::invalidate_referencing_constraints(
            state,
            Some(key.clone()),
            reason,
            provenance,
        );
    }
    true
}

pub(super) fn mark_unmodeled_nullability(
    state: &mut SchemaState,
    key: &RelationKey,
    only: bool,
    if_exists_name: Option<&str>,
    provenance: &SchemaProvenance,
) {
    let relation = &state.relations[key];
    // A suffix outside the creation candidates cannot remove the key. An
    // explicitly named NOT NULL constraint can still own that spelling.
    let bounded_base = relation
        .primary_key
        .as_ref()
        .filter(|primary| primary.possible_names.is_some())
        .and_then(|primary| primary.uncertain_name_base.as_deref());
    if let Some((name, base)) = if_exists_name.zip(bounded_base) {
        if super::super::super::names::could_name_generated_primary_key(base, name)
            && !relation
                .columns
                .iter()
                .any(|column| column.not_null_name.as_deref() == Some(name))
        {
            return;
        }
    }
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
