use super::super::SchemaState;
use super::SchemaNamespaceIndex;
use std::collections::{BTreeMap, BTreeSet};

fn non_empty<K: Ord, V>(map: &BTreeMap<K, BTreeSet<V>>, key: &K) -> bool {
    map.get(key).is_some_and(|items| !items.is_empty())
}

impl SchemaState {
    pub(crate) fn sync_relation_namespace(&mut self, key: &(String, String)) {
        self.namespace_index.clear_relation(key);
        if let Some(relation) = self.relations.get(key) {
            self.namespace_index.insert_relation(key, relation);
        }
    }

    pub(crate) fn rebuild_namespace_index(&mut self) {
        self.namespace_index = SchemaNamespaceIndex::from_relations(&self.relations);
    }

    pub(crate) fn mark_all_index_coverage_uncertain(&mut self) {
        for key in self.relations.keys() {
            self.namespace_index
                .uncertain_index_coverage
                .entry(key.0.clone())
                .or_default()
                .insert(key.1.clone());
        }
    }

    pub(crate) fn schema_has_index_name(&self, schema: &str, name: &str) -> bool {
        non_empty(
            &self.namespace_index.index_owners,
            &(schema.to_owned(), name.to_owned()),
        )
    }

    pub(crate) fn index_owner_names(&self, schema: &str, name: &str) -> Option<&BTreeSet<String>> {
        self.namespace_index
            .index_owners
            .get(&(schema.to_owned(), name.to_owned()))
    }

    pub(crate) fn schema_has_uncertain_index_coverage(&self, schema: &str) -> bool {
        non_empty(
            &self.namespace_index.uncertain_index_coverage,
            &schema.to_owned(),
        )
    }

    pub(crate) fn uncertain_index_coverage_names(&self, schema: &str) -> Option<&BTreeSet<String>> {
        self.namespace_index.uncertain_index_coverage.get(schema)
    }

    pub(crate) fn schema_has_uncertain_index_names(&self, schema: &str) -> bool {
        non_empty(
            &self.namespace_index.uncertain_index_names,
            &schema.to_owned(),
        )
    }

    pub(crate) fn schema_has_possibly_removed_view(&self, schema: &str) -> bool {
        non_empty(
            &self.namespace_index.possibly_removed_views,
            &schema.to_owned(),
        )
    }

    pub(crate) fn schema_has_possible_replacements(&self, schema: &str) -> bool {
        non_empty(
            &self.namespace_index.relations_with_replacements,
            &schema.to_owned(),
        )
    }

    pub(crate) fn has_partition_children(&self, parent: &(String, String)) -> bool {
        non_empty(&self.namespace_index.partition_children, parent)
    }
}
