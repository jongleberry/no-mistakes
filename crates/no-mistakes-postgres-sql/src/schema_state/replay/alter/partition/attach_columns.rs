use super::{resolve, Cat, RelationKey, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::objects::PossibleTableReplacement;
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
    relation.unresolved_partition_parent = None;
    relation.partition_default = default;
    for replacement in &mut relation.possible_replacements {
        replacement.partition_of = Some(parent.clone());
        replacement.unresolved_partition_parent = None;
    }
    relation.refresh_replacement_parents();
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
    } else if !child.coverage.partitions.is_proven() && child.partition_of.as_ref() != Some(&parent)
    {
        let candidate = PossibleTableReplacement {
            partition_of: Some(parent),
            unresolved_partition_parent: None,
            kind: child.kind,
            inherited_from: child.inherited_from.clone(),
            foreign_server: child.foreign_server.clone(),
        };
        if !child.possible_replacements.contains(&candidate) {
            child.possible_replacements.push(candidate);
            child.refresh_replacement_parents();
        }
    }
}
