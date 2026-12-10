use super::{resolve, SchemaProvenance, SchemaState, SqlQualifiedName};
use crate::schema_state::events::SqlSchemaAttachIndex;
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaRelationKind};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::schema_state::replay) fn attach_index(
    state: &mut SchemaState,
    attach: &SqlSchemaAttachIndex,
    provenance: &SchemaProvenance,
) {
    use super::super::super::indexes_sequences::index_owner;
    let Some(parent) = index_owner(state, &attach.parent) else {
        if !attach.if_exists || state.has_relation_opacity() {
            resolve::apply_opaque(
                state,
                None,
                &[Cat::Indexes],
                "ALTER INDEX ATTACH PARTITION parent cannot be resolved statically",
                provenance,
            );
        }
        return;
    };
    let child = index_owner(state, &attach.partition);
    let parent_is_constraint_backed =
        state.relations[&parent].indexes[&attach.parent.name].constraint_backed;
    let link = (
        parent.0.clone(),
        parent.1.clone(),
        attach.parent.name.clone(),
    );
    if let Some(child) = child {
        let relation = state.relations.get_mut(&child).expect("index owner");
        let different_attachment = relation.indexes.iter().any(|(name, index)| {
            name != &attach.partition.name && index.partition_of.as_ref() == Some(&link)
        });
        let index = relation
            .indexes
            .get_mut(&attach.partition.name)
            .expect("existing index");
        if !attach.conditional
            && !different_attachment
            && relation.coverage.partitions.is_proven()
            && relation.partition_of.as_ref() == Some(&parent)
            && index
                .partition_of
                .as_ref()
                .is_none_or(|current| current == &link)
            && (!parent_is_constraint_backed || index.constraint_backed)
        {
            index.partition_of = Some(link);
            return;
        }
        relation.mark_unknown(
            Cat::Indexes,
            "ALTER INDEX ATTACH PARTITION relationship is unproven",
            provenance,
        );
    }
    let target = SqlQualifiedName {
        schema: Some(parent.0),
        name: parent.1,
    };
    resolve::apply_opaque(
        state,
        Some(&target),
        &[Cat::Indexes],
        "ALTER INDEX ATTACH PARTITION relationship is unproven",
        provenance,
    );
}

pub(in crate::schema_state::replay) fn retain_incomplete_parent_coverage(
    state: &mut SchemaState,
    parent: &(String, String),
    provenance: &SchemaProvenance,
) {
    if state
        .relations
        .get(parent)
        .is_none_or(|relation| relation.indexes.is_empty())
    {
        return;
    }
    let mut ancestors = BTreeSet::from([parent.clone()]);
    let mut current = parent;
    while let Some(next) = state
        .relations
        .get(current)
        .and_then(|relation| relation.partition_of.as_ref())
    {
        if !ancestors.insert(next.clone()) {
            break;
        }
        current = next;
    }
    for (schema, table, _) in incomplete_indexes(state) {
        let key = (schema, table);
        if ancestors.contains(&key) {
            state
                .relations
                .get_mut(&key)
                .expect("known index owner")
                .coverage
                .mark_unknown(
                    Cat::Indexes,
                    "partitioned index may remain invalid after removing a partition",
                    provenance,
                );
        }
    }
}

pub(in crate::schema_state::replay) fn finish_index_coverage(state: &mut SchemaState) {
    for (schema, table, name) in incomplete_indexes(state) {
        let relation = state
            .relations
            .get_mut(&(schema, table))
            .expect("index owner");
        let provenance = relation
            .indexes
            .get(&name)
            .expect("incomplete index")
            .provenance
            .clone();
        relation.coverage.mark_unknown(
            Cat::Indexes,
            "partitioned index has incomplete partition attachments",
            &provenance,
        );
    }
}

pub(super) fn incomplete_indexes(state: &SchemaState) -> Vec<(String, String, String)> {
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
                let required = if index.only {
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
