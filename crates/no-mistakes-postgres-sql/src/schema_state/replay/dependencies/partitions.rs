use crate::schema_state::SchemaState;
use std::collections::{BTreeMap, BTreeSet};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn possible_partition_descendants(
    state: &SchemaState,
    roots: Vec<RelationKey>,
) -> BTreeSet<RelationKey> {
    let mut children = BTreeMap::<&RelationKey, Vec<&RelationKey>>::new();
    for (child, relation) in &state.relations {
        if let Some(parent) = &relation.partition_of {
            children.entry(parent).or_default().push(child);
        }
    }
    // These edges can also represent ordinary inheritance. Retain any feasible
    // dependency when an opaque operation prevents distinguishing the two.
    for (child, parents) in &state.possible_tables {
        for parent in parents {
            children.entry(parent).or_default().push(child);
        }
    }
    let mut seen = BTreeSet::new();
    let mut pending = roots;
    while let Some(parent) = pending.pop() {
        if let Some(partitions) = children.remove(&parent) {
            pending.extend(partitions.into_iter().cloned());
        }
        seen.insert(parent);
    }
    seen
}
