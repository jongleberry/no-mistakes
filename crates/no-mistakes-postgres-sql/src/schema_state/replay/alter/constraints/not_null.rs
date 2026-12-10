use super::{Cat, RelationKey, SchemaProvenance, SchemaState};
use crate::schema_state::SqlQualifiedName;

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
            let (schema, name) = key;
            super::super::super::scope::mark_table_change(
                state,
                &SqlQualifiedName {
                    schema: Some(schema),
                    name,
                },
                only,
                &[Cat::Constraints],
                "RENAME CONSTRAINT may target a generated NOT NULL name",
                provenance,
            );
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
