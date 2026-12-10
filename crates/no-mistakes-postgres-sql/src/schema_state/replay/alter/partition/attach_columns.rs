use super::{resolve, Cat, RelationKey, SchemaProvenance, SchemaState, SqlQualifiedName};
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

pub(super) fn mark_possible_attachment(
    state: &mut SchemaState,
    parent: RelationKey,
    name: &SqlQualifiedName,
    provenance: &SchemaProvenance,
) {
    let reason = "conditional ATTACH PARTITION may add a partition link";
    let Some(child) = resolve::existing_mut(state, name) else {
        state
            .relations
            .get_mut(&parent)
            .expect("known parent")
            .mark_unknown(Cat::Partitions, reason, provenance);
        return;
    };
    if child.partition_of.is_none() {
        child.partition_of = Some(parent);
        child
            .coverage
            .mark_possible_partition_removal(reason, provenance);
        for category in [Cat::Columns, Cat::Constraints, Cat::Indexes, Cat::Triggers] {
            child.mark_unknown(category, reason, provenance);
        }
    }
}
