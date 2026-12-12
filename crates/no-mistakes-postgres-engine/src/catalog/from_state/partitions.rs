use super::super::snapshot::SnapshotPartition;
use no_mistakes_postgres_sql::{SchemaForeignKey, SchemaRelation, SchemaRelationKind, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct PartitionFacts<'a> {
    parents: BTreeSet<(&'a str, &'a str)>,
    uncertain_parents: BTreeSet<(&'a str, &'a str)>,
    all_edges_proven: bool,
    partition_counts: BTreeMap<(&'a str, &'a str), (usize, Option<bool>)>,
}

impl<'a> PartitionFacts<'a> {
    pub(super) fn from_state(state: &'a SchemaState) -> Self {
        let mut parents = BTreeSet::new();
        let mut uncertain_parents = BTreeSet::new();
        let mut all_edges_proven = true;
        let mut partition_counts = BTreeMap::<_, (usize, Option<bool>)>::new();
        for (key, relation) in &state.relations {
            uncertain_parents.extend(
                relation
                    .possible_replacement_parents
                    .iter()
                    .map(|(schema, name)| (schema.as_str(), name.as_str())),
            );
            let edges = relation
                .partition_of
                .iter()
                .chain(&relation.inherited_from)
                .map(|(schema, name)| (schema.as_str(), name.as_str()));
            let rename_peer = matching_rename_peer(state, key, relation);
            if relation.coverage.partitions.has_proven_partition_links() || rename_peer.is_some() {
                let counted_parent = relation
                    .partition_of
                    .as_ref()
                    .filter(|_| rename_peer.is_none_or(|peer| key < peer));
                if let Some((schema, name)) = counted_parent {
                    let (count, default_is_leaf) = partition_counts
                        .entry((schema.as_str(), name.as_str()))
                        .or_default();
                    *count += 1;
                    if relation.partition_default {
                        *default_is_leaf =
                            Some(relation.kind != SchemaRelationKind::PartitionedTable);
                    }
                }
                parents.extend(edges);
            } else if relation.coverage.partitions.allows_only_removal() {
                uncertain_parents.extend(edges);
            } else {
                all_edges_proven = false;
            }
        }
        Self {
            parents,
            uncertain_parents,
            all_edges_proven,
            partition_counts,
        }
    }

    pub(super) fn physical_partition(
        &self,
        relation: &SchemaRelation,
    ) -> Option<SnapshotPartition> {
        let key = relation
            .partition_key
            .as_ref()
            .filter(|_| relation.coverage.partitions.has_proven_partition_links())?;
        let (default_leaf_only, default_only) = self.default_only(relation);
        Some(SnapshotPartition {
            key: key.clone(),
            default_only,
            default_leaf_only,
        })
    }

    fn default_only(&self, relation: &SchemaRelation) -> (Option<bool>, Option<bool>) {
        let (count, default_is_leaf) = self
            .partition_counts
            .get(&(relation.schema.as_str(), relation.name.as_str()))
            .copied()
            .unwrap_or_default();
        let has_default = default_is_leaf.is_some();
        let direct_only = if count > usize::from(has_default) {
            Some(false)
        } else {
            self.edges_proven(relation).then_some(has_default)
        };
        let leaf_only = if default_is_leaf == Some(false) {
            Some(false)
        } else {
            direct_only
        };
        (leaf_only, direct_only)
    }

    fn edges_proven(&self, relation: &SchemaRelation) -> bool {
        self.all_edges_proven
            && !self
                .uncertain_parents
                .contains(&(relation.schema.as_str(), relation.name.as_str()))
    }

    pub(super) fn has_descendants(&self, relation: &SchemaRelation) -> Option<bool> {
        if !relation.coverage.partitions.has_proven_partition_links() {
            return None;
        }
        if self
            .parents
            .contains(&(relation.schema.as_str(), relation.name.as_str()))
        {
            Some(true)
        } else {
            self.edges_proven(relation).then_some(false)
        }
    }
}

// Either name refers to the same attachment until replay can change its topology.
fn matching_rename_peer<'a>(
    state: &SchemaState,
    key: &(String, String),
    relation: &'a SchemaRelation,
) -> Option<&'a (String, String)> {
    let peer = relation.rename_attachment_peer()?;
    let other = state.relations.get(peer)?;
    (other.rename_attachment_peer() == Some(key)
        && other.partition_of == relation.partition_of
        && other.partition_default == relation.partition_default
        && other.kind == relation.kind)
        .then_some(peer)
}

#[cfg(test)]
mod tests;

// Match catalog.sql: only partitioned nodes expose cloned foreign keys.
pub(in crate::catalog) fn catalog_foreign_keys(
    relation: &SchemaRelation,
) -> impl Iterator<Item = (&String, &SchemaForeignKey)> {
    relation.foreign_keys.iter().filter(|(_, key)| {
        key.partition_of.is_none() || relation.kind == SchemaRelationKind::PartitionedTable
    })
}
