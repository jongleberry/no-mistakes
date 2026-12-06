use super::{RelationKey, SchemaState};
use std::collections::BTreeMap;

pub(super) fn inherit(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    default: bool,
) {
    let parent_columns: BTreeMap<_, _> = state.relations[parent]
        .columns
        .iter()
        .map(|column| {
            (
                column.name.clone(),
                (
                    !column.nullable && !column.not_null_no_inherit,
                    column.identity,
                ),
            )
        })
        .collect();
    let relation = state.relations.get_mut(child).expect("existing partition");
    relation.partition_of = Some(parent.clone());
    relation.partition_default = default;
    for column in &mut relation.columns {
        column.local = false;
        column.inheritance_count = 1;
        if let Some(&(inherits_not_null, identity)) = parent_columns.get(&column.name) {
            column.local_not_null &= !inherits_not_null;
            column.identity = identity.or(column.identity);
        }
    }
}
