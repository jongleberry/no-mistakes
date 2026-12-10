use super::{RelationKey, SchemaState};

pub(super) fn rename(state: &mut SchemaState, key: RelationKey, old: &str, new: &str, only: bool) {
    let old_name =
        |column: &crate::schema_state::SchemaColumn| column.not_null_name.as_deref() == Some(old);
    let Some(column) = state.relations[&key]
        .columns
        .iter()
        .find(|column| old_name(column))
    else {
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
