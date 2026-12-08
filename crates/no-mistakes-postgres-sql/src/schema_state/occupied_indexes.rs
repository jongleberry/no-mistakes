use std::collections::BTreeMap;
#[cfg(debug_assertions)]
use std::collections::BTreeSet;

pub(crate) type RelationKey = (String, String);

/// Derived `(schema, index_name) -> owner_relation_keys` index kept alongside `SchemaState`.
/// Retains multiple owners when opaque schema renames leave stale relations with the same
/// `(schema, index_name)`, returning the most recently registered owner.
/// Ignored during serialization and equality so JSON round-trips match replayed states.
#[derive(Debug, Clone, Default)]
pub(crate) struct OccupiedIndexMap(BTreeMap<RelationKey, Vec<RelationKey>>);

impl PartialEq for OccupiedIndexMap {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for OccupiedIndexMap {}

impl OccupiedIndexMap {
    pub(crate) fn contains(&self, schema: &str, name: &str) -> bool {
        self.0.contains_key(&(schema.to_string(), name.to_string()))
    }

    pub(crate) fn owner(&self, schema: &str, name: &str) -> Option<&RelationKey> {
        self.0
            .get(&(schema.to_string(), name.to_string()))
            .and_then(|owners| owners.last())
    }

    pub(crate) fn insert(&mut self, owner: &RelationKey, index_name: &str) {
        let owners = self
            .0
            .entry((owner.0.clone(), index_name.to_string()))
            .or_default();
        owners.retain(|existing| existing != owner);
        owners.push(owner.clone());
    }

    pub(crate) fn remove(&mut self, owner: &RelationKey, index_name: &str) {
        let key = (owner.0.clone(), index_name.to_string());
        if let Some(owners) = self.0.get_mut(&key) {
            owners.retain(|existing| existing != owner);
            if owners.is_empty() {
                self.0.remove(&key);
            }
        }
    }

    pub(crate) fn remove_owner(
        &mut self,
        owner: &RelationKey,
        index_names: impl Iterator<Item = impl AsRef<str>>,
    ) {
        for name in index_names {
            self.remove(owner, name.as_ref());
        }
    }

    pub(crate) fn rename_owner(
        &mut self,
        old: &RelationKey,
        new: &RelationKey,
        index_names: impl Iterator<Item = impl AsRef<str>>,
    ) {
        for name in index_names {
            self.remove(old, name.as_ref());
            self.insert(new, name.as_ref());
        }
    }

    pub(crate) fn discard_temporary(
        &mut self,
        relations: &BTreeMap<RelationKey, super::SchemaRelation>,
    ) {
        self.0.retain(|(schema, _), owners| {
            if schema == "pg_temp" {
                return false;
            }
            owners.retain(|owner| {
                relations
                    .get(owner)
                    .is_some_and(|relation| !relation.temporary)
            });
            !owners.is_empty()
        });
    }

    #[cfg(debug_assertions)]
    pub(crate) fn matches(&self, relations: &BTreeMap<RelationKey, super::SchemaRelation>) -> bool {
        let mut expected: BTreeMap<RelationKey, BTreeSet<RelationKey>> = BTreeMap::new();
        for (owner, relation) in relations {
            for index_name in relation.indexes.keys() {
                expected
                    .entry((owner.0.clone(), index_name.clone()))
                    .or_default()
                    .insert(owner.clone());
            }
        }
        self.0.len() == expected.len()
            && self.0.iter().all(|(key, owners)| {
                expected.get(key).is_some_and(|want| {
                    owners.len() == want.len() && owners.iter().all(|owner| want.contains(owner))
                })
            })
    }
}
