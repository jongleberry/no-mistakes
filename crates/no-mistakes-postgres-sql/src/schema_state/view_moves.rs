use super::{SchemaRelationKind, SchemaState};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct PossibleMovedIndexes {
    pub(super) names: BTreeSet<String>,
    pub(super) incomplete: bool,
    pub(super) cleared: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PossibleViewRename {
    pub(super) source: (String, String),
    pub(super) source_step: usize,
    pub(super) rename_step: usize,
    pub(super) kind: SchemaRelationKind,
}

impl SchemaState {
    pub(super) fn possibly_moved_index(&self, schema: &str, name: &str) -> bool {
        self.possible_moved_indexes
            .range((schema.to_owned(), String::new())..)
            .take_while(|((owner, _), _)| owner == schema)
            .any(|(_, indexes)| {
                indexes.names.contains(name)
                    || (indexes.incomplete && !indexes.cleared.contains(name))
            })
    }

    pub(super) fn possibly_moved_relation_name(&self, schema: &str, name: &str) -> bool {
        self.possible_moved_indexes
            .contains_key(&(schema.to_owned(), name.to_owned()))
            || self.possibly_moved_index(schema, name)
    }

    pub(super) fn clear_moved_index(&mut self, schema: &str, name: &str) {
        for (_, indexes) in self
            .possible_moved_indexes
            .range_mut((schema.to_owned(), String::new())..)
            .take_while(|((owner, _), _)| owner == schema)
        {
            indexes.names.remove(name);
            if indexes.incomplete {
                indexes.cleared.insert(name.to_owned());
            }
        }
    }

    #[doc(hidden)]
    pub fn has_possible_view_moves(&self, schema: Option<&str>) -> bool {
        self.possible_moved_indexes
            .keys()
            .any(|(destination, _)| schema.is_none_or(|schema| schema == destination))
    }
}
