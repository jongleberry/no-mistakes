use super::SchemaRelation;
use std::collections::{BTreeMap, BTreeSet};

mod queries;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SchemaNamespaceIndex {
    index_owners: BTreeMap<(String, String), BTreeSet<String>>,
    relation_indexes: BTreeMap<(String, String), BTreeSet<String>>,
    uncertain_index_coverage: BTreeMap<String, BTreeSet<String>>,
    uncertain_index_names: BTreeMap<String, BTreeSet<(String, String)>>,
    possibly_removed_views: BTreeMap<String, BTreeSet<String>>,
    relations_with_replacements: BTreeMap<String, BTreeSet<String>>,
    partition_children: BTreeMap<(String, String), BTreeSet<(String, String)>>,
    relation_parent: BTreeMap<(String, String), (String, String)>,
}

impl SchemaNamespaceIndex {
    pub(crate) fn from_relations(relations: &BTreeMap<(String, String), SchemaRelation>) -> Self {
        let mut index = Self::default();
        for (key, relation) in relations {
            index.insert_relation(key, relation);
        }
        index
    }

    pub(crate) fn clear_relation(&mut self, key: &(String, String)) {
        if let Some(old_indexes) = self.relation_indexes.remove(key) {
            for index_name in old_indexes {
                remove_from_set(
                    &mut self.index_owners,
                    &(key.0.clone(), index_name.clone()),
                    &key.1,
                );
                remove_from_set(
                    &mut self.uncertain_index_names,
                    &key.0,
                    &(key.1.clone(), index_name),
                );
            }
        }
        remove_from_set(&mut self.uncertain_index_coverage, &key.0, &key.1);
        remove_from_set(&mut self.possibly_removed_views, &key.0, &key.1);
        remove_from_set(&mut self.relations_with_replacements, &key.0, &key.1);
        if let Some(old_parent) = self.relation_parent.remove(key) {
            remove_from_set(&mut self.partition_children, &old_parent, key);
        }
    }

    pub(crate) fn insert_relation(&mut self, key: &(String, String), relation: &SchemaRelation) {
        let mut add_indexes = BTreeSet::new();
        for (index_name, index) in &relation.indexes {
            add_indexes.insert(index_name.clone());
            self.index_owners
                .entry((key.0.clone(), index_name.clone()))
                .or_default()
                .insert(key.1.clone());
            if index.name_uncertain {
                self.uncertain_index_names
                    .entry(key.0.clone())
                    .or_default()
                    .insert((key.1.clone(), index_name.clone()));
            }
        }
        if !add_indexes.is_empty() {
            self.relation_indexes.insert(key.clone(), add_indexes);
        }
        if !relation.coverage.indexes.is_proven() {
            self.uncertain_index_coverage
                .entry(key.0.clone())
                .or_default()
                .insert(key.1.clone());
        }
        if relation
            .view
            .as_ref()
            .is_some_and(|view| view.possibly_removed)
        {
            self.possibly_removed_views
                .entry(key.0.clone())
                .or_default()
                .insert(key.1.clone());
        }
        if !relation.possible_replacements.is_empty() {
            self.relations_with_replacements
                .entry(key.0.clone())
                .or_default()
                .insert(key.1.clone());
        }
        if let Some(parent) = &relation.partition_of {
            self.partition_children
                .entry(parent.clone())
                .or_default()
                .insert(key.clone());
            self.relation_parent.insert(key.clone(), parent.clone());
        }
    }
}

#[cfg(test)]
mod tests;

fn remove_from_set<K: Ord, V: Ord>(map: &mut BTreeMap<K, BTreeSet<V>>, key: &K, value: &V) {
    if let Some(set) = map.get_mut(key) {
        set.remove(value);
        if set.is_empty() {
            map.remove(key);
        }
    }
}
