use no_mistakes_postgres_sql::{SchemaRelation, SchemaRelationKind, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct PartitionFacts<'a> {
    parents: BTreeSet<(&'a str, &'a str)>,
    all_edges_proven: bool,
    partition_counts: BTreeMap<(&'a str, &'a str), (usize, bool)>,
}

impl<'a> PartitionFacts<'a> {
    pub(super) fn from_state(state: &'a SchemaState) -> Self {
        let mut parents = BTreeSet::new();
        let mut all_edges_proven = true;
        let mut partition_counts = BTreeMap::<_, (usize, bool)>::new();
        for relation in state.relations.values() {
            if relation.coverage.partitions.is_proven() {
                if let Some((schema, name)) = &relation.partition_of {
                    let (count, has_default_leaf) = partition_counts
                        .entry((schema.as_str(), name.as_str()))
                        .or_default();
                    *count += 1;
                    *has_default_leaf |= relation.partition_default
                        && relation.kind != SchemaRelationKind::PartitionedTable;
                }
                parents.extend(
                    relation
                        .partition_of
                        .iter()
                        .chain(&relation.inherited_from)
                        .map(|(schema, name)| (schema.as_str(), name.as_str())),
                );
            } else {
                all_edges_proven = false;
            }
        }
        Self {
            parents,
            all_edges_proven,
            partition_counts,
        }
    }

    pub(super) fn default_only(&self, relation: &SchemaRelation) -> Option<bool> {
        let (count, has_default_leaf) = self
            .partition_counts
            .get(&(relation.schema.as_str(), relation.name.as_str()))
            .copied()
            .unwrap_or_default();
        if count > usize::from(has_default_leaf) {
            return Some(false);
        }
        self.all_edges_proven.then_some(has_default_leaf)
    }

    pub(super) fn has_descendants(&self, relation: &SchemaRelation) -> Option<bool> {
        if !relation.coverage.partitions.is_proven() {
            return None;
        }
        if self
            .parents
            .contains(&(relation.schema.as_str(), relation.name.as_str()))
        {
            Some(true)
        } else {
            self.all_edges_proven.then_some(false)
        }
    }
}
