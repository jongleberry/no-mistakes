use super::{ownership, resolve, SchemaProvenance, SqlQualifiedName};
use crate::schema_state::{objects::SchemaSequence, SchemaState};

pub(in crate::schema_state::replay) fn create_sequence(
    state: &mut SchemaState,
    name: &SqlQualifiedName,
    if_not_exists: bool,
    temporary: bool,
    owned_by: Option<Option<&[String]>>,
    provenance: &SchemaProvenance,
) {
    let schema = if temporary {
        "pg_temp".to_string()
    } else {
        resolve::creation_schema(state, name.schema.as_deref())
    };
    let resolved_change = owned_by
        .flatten()
        .and_then(|parts| ownership::resolve_owner(state, parts));
    if if_not_exists && resolve::schema_name_taken(state, &schema, &name.name) {
        ownership::merge_guarded_creation(state, (schema, name.name.clone()), resolved_change);
        return;
    }
    state.insert_replayed_sequence(SchemaSequence {
        possible_owners: Vec::new(),
        name_uncertain: if_not_exists && state.has_competing_index(&schema, &name.name),
        comment: None,
        comment_provenance: None,
        schema,
        name: name.name.clone(),
        owned_by: resolved_change,
        provenance: provenance.clone(),
    });
}

pub(in crate::schema_state::replay) fn has_uncertain_sequence_names(
    state: &SchemaState,
    schema: &str,
) -> bool {
    state
        .uncertain_sequence_names
        .range((schema.to_owned(), String::new())..)
        .next()
        .is_some_and(|(owner, _)| owner == schema)
}

impl SchemaState {
    pub(super) fn record_sequence_competitor(
        &mut self,
        key: (String, String),
        owner: (String, String),
        index: &super::SqlSchemaCreateIndex,
    ) {
        let keys = self
            .competing_sequence_indexes
            .entry(key)
            .or_default()
            .entry(owner)
            .or_default();
        if index.unique && index.predicate.is_none() {
            if let Some(columns) = index
                .keys
                .iter()
                .map(|key| key.column.clone())
                .collect::<Option<Vec<_>>>()
            {
                if !keys.contains(&columns) {
                    keys.push(columns);
                }
            }
        }
    }

    pub(super) fn has_competing_index(&self, schema: &str, name: &str) -> bool {
        self.competing_sequence_indexes
            .contains_key(&(schema.to_owned(), name.to_owned()))
    }

    pub(in crate::schema_state::replay) fn insert_replayed_sequence(
        &mut self,
        sequence: SchemaSequence,
    ) {
        let key = (sequence.schema.clone(), sequence.name.clone());
        if sequence.name_uncertain {
            self.uncertain_sequence_names.insert(key.clone());
        } else {
            self.uncertain_sequence_names.remove(&key);
        }
        if !sequence.name_uncertain {
            self.competing_sequence_indexes.remove(&key);
        }
        self.sequences.insert(key, sequence);
    }

    pub(in crate::schema_state::replay) fn remove_replayed_sequence(
        &mut self,
        key: &(String, String),
    ) -> Option<SchemaSequence> {
        self.uncertain_sequence_names.remove(key);
        self.sequences.remove(key)
    }

    pub(in crate::schema_state::replay) fn retain_replayed_sequences(
        &mut self,
        mut keep: impl FnMut(&(String, String), &mut SchemaSequence) -> bool,
    ) {
        let uncertain_names = &mut self.uncertain_sequence_names;
        self.sequences.retain(|key, sequence| {
            let retained = keep(key, sequence);
            if retained && sequence.name_uncertain {
                uncertain_names.insert(key.clone());
            } else if !retained && sequence.name_uncertain {
                uncertain_names.remove(key);
            }
            retained
        });
    }
}

#[cfg(test)]
mod tests;

impl SchemaSequence {
    pub(in crate::schema_state::replay) fn owners_mut(
        &mut self,
    ) -> impl Iterator<Item = &mut (String, String, String)> {
        self.owned_by
            .iter_mut()
            .chain(self.possible_owners.iter_mut().flatten())
    }

    pub(in crate::schema_state::replay) fn loses_all_owners(
        &mut self,
        dropped: impl Fn(&(String, String, String)) -> bool,
    ) -> bool {
        if self.possible_owners.is_empty() {
            return self.owned_by.as_ref().is_some_and(dropped);
        }
        let before = self.possible_owners.len();
        self.possible_owners
            .retain(|owner| !owner.as_ref().is_some_and(&dropped));
        self.name_uncertain |= before != self.possible_owners.len();
        self.possible_owners.is_empty()
    }
}

type RelationKey = (String, String);

impl SchemaState {
    pub(in crate::schema_state::replay) fn sequence_or_index_possible(
        &self,
        key: &RelationKey,
    ) -> bool {
        self.uncertain_sequence_names.contains(key)
            || self.competing_sequence_indexes.contains_key(key)
    }

    pub(in crate::schema_state::replay) fn forget_competing_indexes(
        &mut self,
        owner: &RelationKey,
    ) {
        self.competing_sequence_indexes.retain(|_, owners| {
            owners.remove(owner);
            !owners.is_empty()
        });
    }

    pub(in crate::schema_state::replay) fn move_competing_indexes(
        &mut self,
        old: &RelationKey,
        new: &RelationKey,
    ) {
        let mut moved = Vec::new();
        self.competing_sequence_indexes.retain(|(_, name), owners| {
            if let Some(keys) = owners.remove(old) {
                moved.push((name.clone(), keys));
            }
            !owners.is_empty()
        });
        for (name, keys) in moved {
            self.competing_sequence_indexes
                .entry((new.0.clone(), name))
                .or_default()
                .insert(new.clone(), keys);
        }
    }
}
