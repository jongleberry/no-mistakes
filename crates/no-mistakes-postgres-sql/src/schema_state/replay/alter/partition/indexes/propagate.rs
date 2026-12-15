use super::{
    copy_index, indexes_in_creation_order, mark_attachment_unknown, AttachmentGap, CopyIndex,
    CopyMode, OccupiedIndexNames, RelationKey, SchemaProvenance, SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

type PartitionChildren = BTreeMap<RelationKey, Vec<RelationKey>>;

pub(in crate::schema_state::replay::alter::partition) fn attach_indexes(
    state: &mut SchemaState,
    parent: &RelationKey,
    child: &RelationKey,
    provenance: &SchemaProvenance,
) {
    let indexes = indexes_in_creation_order(state, parent);
    let unresolved_primary = has_unresolved_primary_index(state, parent);
    if indexes.is_empty() && !unresolved_primary {
        return;
    }
    let children = partition_children(state);
    let mut occupied = OccupiedIndexNames::default();
    let incomplete = if state.relations[child].indexes.is_empty() {
        BTreeSet::new()
    } else {
        super::super::index_attach::incomplete_indexes(state)
            .into_iter()
            .filter_map(|(schema, table, name)| {
                (schema == child.0 && table == child.1).then_some(name)
            })
            .collect()
    };
    for index in indexes {
        let constraint_backed = index.constraint_backed;
        let attachment = copy_index(
            state,
            parent,
            child,
            index,
            CopyMode::Attach(&incomplete),
            &mut occupied,
            provenance,
        );
        match attachment {
            CopyIndex::Created(name) => {
                propagate(state, child, name, &children, &mut occupied, provenance)
            }
            CopyIndex::Unknown => mark_descendants_unknown(
                state,
                child,
                &children,
                AttachmentGap::UnprovenIndex { constraint_backed },
                &mut occupied,
                provenance,
            ),
            CopyIndex::Reused | CopyIndex::Skipped => {}
        }
    }
    if unresolved_primary {
        let gap = AttachmentGap::UnresolvedPrimary;
        mark_attachment_unknown(
            state.relations.get_mut(child).expect("existing partition"),
            gap,
            provenance,
        );
        mark_descendants_unknown(state, child, &children, gap, &mut occupied, provenance);
    }
}

pub(in crate::schema_state::replay) fn propagate_index(
    state: &mut SchemaState,
    root: &RelationKey,
    index: &str,
    provenance: &SchemaProvenance,
) {
    let children = partition_children(state);
    let mut occupied = OccupiedIndexNames::default();
    if !state.relations[root].indexes.contains_key(index) {
        mark_descendants_unknown(
            state,
            root,
            &children,
            AttachmentGap::UnresolvedPrimary,
            &mut occupied,
            provenance,
        );
        return;
    }
    propagate(
        state,
        root,
        index.to_string(),
        &children,
        &mut occupied,
        provenance,
    );
}

pub(super) fn has_unresolved_primary_index(state: &SchemaState, parent: &RelationKey) -> bool {
    let relation = &state.relations[parent];
    (!relation.coverage.primary_key_proven() && relation.coverage.non_primary_constraints_proven())
        || relation.primary_key.as_ref().is_some_and(|primary| {
            primary.uncertain_name_base.is_some() || !relation.indexes.contains_key(&primary.name)
        })
}

fn partition_children(state: &SchemaState) -> PartitionChildren {
    let mut children = PartitionChildren::new();
    for (key, relation) in &state.relations {
        if let Some(parent) = &relation.partition_of {
            children
                .entry(parent.clone())
                .or_default()
                .push(key.clone());
        }
    }
    children
}

fn propagate(
    state: &mut SchemaState,
    root: &RelationKey,
    index: String,
    children: &PartitionChildren,
    occupied: &mut OccupiedIndexNames,
    provenance: &SchemaProvenance,
) {
    let mut visited = BTreeSet::from([root]);
    let mut pending = vec![(root, index)];
    while let Some((parent, name)) = pending.pop() {
        for child in children.get(parent).into_iter().flatten() {
            if !visited.insert(child) {
                continue;
            }
            let index = state.relations[parent].indexes[&name].clone();
            let constraint_backed = index.constraint_backed;
            match copy_index(
                state,
                parent,
                child,
                index,
                CopyMode::Partition,
                occupied,
                provenance,
            ) {
                CopyIndex::Created(name) => pending.push((child, name)),
                CopyIndex::Unknown => mark_descendants_unknown(
                    state,
                    child,
                    children,
                    AttachmentGap::UnprovenIndex { constraint_backed },
                    occupied,
                    provenance,
                ),
                CopyIndex::Reused | CopyIndex::Skipped => {}
            }
        }
    }
}

fn mark_descendants_unknown(
    state: &mut SchemaState,
    root: &RelationKey,
    children: &PartitionChildren,
    gap: AttachmentGap,
    occupied: &mut OccupiedIndexNames,
    provenance: &SchemaProvenance,
) {
    let mut visited = BTreeSet::from([root]);
    let mut pending = vec![root];
    while let Some(parent) = pending.pop() {
        for child in children.get(parent).into_iter().flatten() {
            if visited.insert(child) {
                let relation = state.relations.get_mut(child).expect("existing partition");
                mark_attachment_unknown(relation, gap, provenance);
                occupied.mark_uncertain(&child.0);
                pending.push(child);
            }
        }
    }
}

#[cfg(test)]
mod tests;
