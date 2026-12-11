use crate::schema_state::{objects::SchemaSequence, SchemaState};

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
        mut keep: impl FnMut(&(String, String), &SchemaSequence) -> bool,
    ) {
        let uncertain_names = &mut self.uncertain_sequence_names;
        self.sequences.retain(|key, sequence| {
            let retained = keep(key, sequence);
            if !retained && sequence.name_uncertain {
                uncertain_names.remove(key);
            }
            retained
        });
    }
}

#[cfg(test)]
mod tests;
