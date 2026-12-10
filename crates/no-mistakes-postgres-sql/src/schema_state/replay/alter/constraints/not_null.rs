use super::{Cat, RelationKey, SchemaProvenance, SchemaState};

pub(super) fn rename(
    state: &mut SchemaState,
    key: RelationKey,
    old: &str,
    new: &str,
    only: bool,
    provenance: &SchemaProvenance,
) {
    let old_name =
        |column: &crate::schema_state::SchemaColumn| column.not_null_name.as_deref() == Some(old);
    let Some(column) = state.relations[&key]
        .columns
        .iter()
        .find(|column| old_name(column))
    else {
        if super::super::super::guards::could_be_generated_not_null(old)
            && state.relations[&key]
                .columns
                .iter()
                .any(|column| !column.nullable && column.not_null_name.is_none())
        {
            for target in super::super::mutation_targets(state, key, only) {
                state
                    .relations
                    .get_mut(&target)
                    .expect("existing mutation target")
                    .coverage
                    .mark_unknown(
                        Cat::Constraints,
                        "RENAME CONSTRAINT may target a generated NOT NULL name",
                        provenance,
                    );
            }
        }
        return;
    };
    let targets = super::super::mutation_targets(state, key, only || column.not_null_no_inherit);
    for target in targets {
        if let Some(column) = state
            .relations
            .get_mut(&target)
            .and_then(|relation| relation.columns.iter_mut().find(|column| old_name(column)))
        {
            column.not_null_name = Some(new.to_owned());
        }
    }
}
