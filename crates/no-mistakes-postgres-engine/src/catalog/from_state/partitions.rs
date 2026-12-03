use no_mistakes_postgres_sql::{SchemaRelation, SchemaState};
use std::collections::BTreeSet;

pub(super) struct PartitionFacts<'a> {
    parents: BTreeSet<(&'a str, &'a str)>,
    all_edges_proven: bool,
}

impl<'a> PartitionFacts<'a> {
    pub(super) fn from_state(state: &'a SchemaState) -> Self {
        let mut parents = BTreeSet::new();
        let mut all_edges_proven = true;
        for relation in state.relations.values() {
            if relation.coverage.partitions.is_proven() {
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
        }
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
