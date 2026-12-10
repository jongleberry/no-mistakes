use super::{SchemaRelationKind, SchemaState};

impl SchemaState {
    /// Kind of an omitted relation when the retained and possible bindings agree.
    pub fn omitted_relation_kind(&self, key: &(String, String)) -> Option<SchemaRelationKind> {
        let retained = self.relations.get(key).map(|relation| relation.kind);
        if !self.possible_tables.contains_key(key) {
            return retained;
        }
        match self.possible_creation_kinds.get(key) {
            Some(possible) => possible
                .filter(|kind| retained.is_none_or(|known| is_table(known) == is_table(*kind))),
            None => retained,
        }
    }

    pub(super) fn record_possible_creation_kind(
        &mut self,
        key: (String, String),
        kind: SchemaRelationKind,
    ) {
        self.possible_creation_kinds
            .entry(key)
            .and_modify(|existing| {
                if *existing != Some(kind) {
                    *existing = None;
                }
            })
            .or_insert(Some(kind));
    }
}

fn is_table(kind: SchemaRelationKind) -> bool {
    matches!(
        kind,
        SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
    )
}
