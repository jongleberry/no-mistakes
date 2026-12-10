use crate::schema_state::{SchemaRelationKind, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::schema_state::replay::alter::partition) fn incomplete_indexes(
    state: &SchemaState,
) -> Vec<(String, String, String)> {
    let mut partition_counts = BTreeMap::new();
    let mut foreign_counts = BTreeMap::new();
    let mut attachment_counts = BTreeMap::new();
    for relation in state.relations.values() {
        if let Some(parent) = &relation.partition_of {
            if relation.kind == SchemaRelationKind::ForeignTable {
                *foreign_counts.entry(parent.clone()).or_insert(0usize) += 1;
                continue;
            }
            *partition_counts.entry(parent.clone()).or_insert(0usize) += 1;
            for index in relation.indexes.values() {
                if let Some(link) = &index.partition_of {
                    if link.0 == parent.0 && link.1 == parent.1 {
                        *attachment_counts.entry(link.clone()).or_insert(0usize) += 1;
                    }
                }
            }
        }
    }
    let mut pending: Vec<_> = state
        .relations
        .iter()
        .filter(|(_, relation)| relation.kind == SchemaRelationKind::PartitionedTable)
        .flat_map(|(key, relation)| {
            let required = partition_counts.get(key).copied().unwrap_or(0);
            let foreign = foreign_counts.get(key).copied().unwrap_or(0);
            let attachment_counts = &attachment_counts;
            relation.indexes.iter().filter_map(move |(name, index)| {
                // Recursive creation skips foreign leaves. Explicit attachment still
                // checks every direct partition when validating an ONLY index.
                let required = if index.needs_explicit_validation {
                    required + foreign
                } else {
                    required
                };
                let candidate = (key.0.clone(), key.1.clone(), name.clone());
                (attachment_counts.get(&candidate).copied().unwrap_or(0) != required)
                    .then_some(candidate)
            })
        })
        .collect();
    let mut visited = BTreeSet::new();
    let mut incomplete = Vec::new();
    while let Some((schema, table, name)) = pending.pop() {
        if !visited.insert((schema.clone(), table.clone(), name.clone())) {
            continue;
        }
        let Some(index) = state
            .relations
            .get(&(schema.clone(), table.clone()))
            .and_then(|relation| relation.indexes.get(&name))
        else {
            continue;
        };
        pending.extend(index.partition_of.iter().cloned());
        incomplete.push((schema, table, name));
    }
    incomplete
}

// Explicit attachment can validate its parent and already-attached ancestors.
// Once valid, adding a foreign partition cannot invalidate those indexes.
pub(super) fn remember_valid_attachments(
    state: &mut SchemaState,
    mut key: (String, String, String),
) {
    let mut incomplete = None;
    let mut visited = BTreeSet::new();
    while visited.insert(key.clone()) {
        let (schema, table, name) = &key;
        let relation = (schema.clone(), table.clone());
        let Some(index) = state
            .relations
            .get(&relation)
            .and_then(|relation| relation.indexes.get(name))
        else {
            break;
        };
        let parent = index.partition_of.clone();
        if index.needs_explicit_validation {
            if incomplete
                .get_or_insert_with(|| incomplete_indexes(state))
                .contains(&key)
            {
                break;
            }
            state
                .relations
                .get_mut(&relation)
                .expect("index owner")
                .indexes
                .get_mut(name)
                .expect("existing index")
                .needs_explicit_validation = false;
        }
        let Some(parent) = parent else {
            break;
        };
        key = parent;
    }
}
