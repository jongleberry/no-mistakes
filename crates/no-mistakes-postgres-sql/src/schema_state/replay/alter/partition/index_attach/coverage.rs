use crate::schema_state::{SchemaRelationKind, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

type RelationKey = (String, String);
pub(super) type IndexKey = (String, String, String);

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::schema_state) struct AttachmentCoverage {
    partitions: BTreeMap<RelationKey, (usize, usize)>,
    attachments: BTreeMap<IndexKey, usize>,
    incomplete_children: BTreeMap<IndexKey, usize>,
    incomplete: BTreeSet<IndexKey>,
}

impl AttachmentCoverage {
    pub(in crate::schema_state::replay) fn has_partitions(&self, owner: &RelationKey) -> bool {
        self.partitions.contains_key(owner)
    }

    fn collect(state: &SchemaState, mut on_incomplete: impl FnMut(&IndexKey)) -> Self {
        #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
        tests::SCANS.set(tests::SCANS.get() + 1);
        let mut coverage = Self::default();
        for relation in state.relations.values() {
            let Some(parent) = &relation.partition_of else {
                continue;
            };
            let counts = coverage.partitions.entry(parent.clone()).or_default();
            if relation.kind == SchemaRelationKind::ForeignTable {
                counts.1 += 1;
                continue;
            }
            counts.0 += 1;
            for link in relation
                .indexes
                .values()
                .filter_map(|index| index.partition_of.as_ref())
            {
                if link.0 == parent.0 && link.1 == parent.1 {
                    *coverage.attachments.entry(link.clone()).or_default() += 1;
                }
            }
        }
        let mut pending = Vec::new();
        for (owner, relation) in &state.relations {
            if relation.kind != SchemaRelationKind::PartitionedTable {
                continue;
            }
            for (name, index) in &relation.indexes {
                let key = (owner.0.clone(), owner.1.clone(), name.clone());
                if coverage.missing_attachments(owner, &key, index.needs_explicit_validation) {
                    pending.push(key);
                }
            }
        }
        while let Some(key) = pending.pop() {
            let Some(index) = state
                .relations
                .get(&(key.0.clone(), key.1.clone()))
                .and_then(|relation| relation.indexes.get(&key.2))
            else {
                continue;
            };
            if coverage.incomplete.insert(key.clone()) {
                on_incomplete(&key);
                if let Some(parent) = &index.partition_of {
                    *coverage
                        .incomplete_children
                        .entry(parent.clone())
                        .or_default() += 1;
                    pending.push(parent.clone());
                }
            }
        }
        coverage
    }

    fn missing_attachments(&self, owner: &RelationKey, index: &IndexKey, explicit: bool) -> bool {
        let (local, foreign) = self.partitions.get(owner).copied().unwrap_or_default();
        // Recursive creation skips foreign leaves. ON ONLY validation counts them.
        let required = local + if explicit { foreign } else { 0 };
        self.attachments.get(index).copied().unwrap_or_default() != required
    }

    fn add_attachment(&mut self, child: &IndexKey, parent: &IndexKey, count_attachment: bool) {
        if count_attachment {
            *self.attachments.entry(parent.clone()).or_default() += 1;
        }
        if self.incomplete.contains(child) {
            *self.incomplete_children.entry(parent.clone()).or_default() += 1;
        }
    }

    fn refresh_ancestors(&mut self, state: &mut SchemaState, mut key: IndexKey) {
        let mut visited = BTreeSet::new();
        while visited.insert(key.clone()) {
            let owner = (key.0.clone(), key.1.clone());
            let Some(relation) = state.relations.get_mut(&owner) else {
                break;
            };
            let partitioned = relation.kind == SchemaRelationKind::PartitionedTable;
            let Some(index) = relation.indexes.get_mut(&key.2) else {
                break;
            };
            let incomplete = self
                .incomplete_children
                .get(&key)
                .copied()
                .unwrap_or_default()
                > 0
                || partitioned
                    && self.missing_attachments(&owner, &key, index.needs_explicit_validation);
            if !incomplete {
                index.needs_explicit_validation = false;
            }
            let changed = if incomplete {
                self.incomplete.insert(key)
            } else {
                self.incomplete.remove(&key)
            };
            let Some(parent) = &index.partition_of else {
                break;
            };
            if changed {
                let count = self.incomplete_children.entry(parent.clone()).or_default();
                if incomplete {
                    *count += 1;
                } else {
                    *count -= 1;
                }
            }
            key = parent.clone();
        }
    }
}

pub(in crate::schema_state::replay) fn prepare_created_index(
    state: &mut SchemaState,
    owner: &RelationKey,
    name: &str,
    only: bool,
    needs_explicit_validation: bool,
) {
    let relation = &state.relations[owner];
    let partitioned = relation.kind == SchemaRelationKind::PartitionedTable;
    if relation.indexes.contains_key(name) || (partitioned && !only) {
        state.attachment_coverage = None;
        return;
    }
    if !partitioned || !only {
        return;
    }
    let key = (owner.0.clone(), owner.1.clone(), name.to_string());
    if let Some(coverage) = state.attachment_coverage.as_mut() {
        if coverage.missing_attachments(owner, &key, needs_explicit_validation) {
            coverage.incomplete.insert(key);
        }
    }
}

pub(in crate::schema_state::replay::alter::partition) fn incomplete_indexes(
    state: &SchemaState,
) -> Vec<IndexKey> {
    let mut incomplete = Vec::new();
    AttachmentCoverage::collect(state, |key| incomplete.push(key.clone()));
    incomplete
}

// Retain validation after an explicit attachment completes an index. A later
// foreign partition does not invalidate an index PostgreSQL already validated.
pub(super) fn remember_valid_attachments(
    state: &mut SchemaState,
    child: IndexKey,
    parent: IndexKey,
    newly_attached: bool,
    local: bool,
) {
    let mut coverage = if let Some(mut coverage) = state.attachment_coverage.take() {
        if newly_attached {
            coverage.add_attachment(&child, &parent, local);
        }
        coverage
    } else {
        AttachmentCoverage::collect(state, |_| {})
    };
    coverage.refresh_ancestors(state, parent);
    state.attachment_coverage = Some(coverage);
}
