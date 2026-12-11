use super::{SchemaRelationKind, SchemaState};

impl SchemaState {
    /// A representative kind when every feasible binding is a table or every one is a view.
    pub fn omitted_relation_kind(&self, key: &(String, String)) -> Option<SchemaRelationKind> {
        let retained = self.relations.get(key).map(|relation| relation.kind);
        if !self.possible_tables.contains_key(key) {
            return retained;
        }
        let Some(possible) = self.possible_creation_kinds.get(key) else {
            return retained;
        };
        let kind = retained.or_else(|| possible.first().copied())?;
        possible
            .iter()
            .all(|candidate| is_table(*candidate) == is_table(kind))
            .then_some(kind)
    }

    pub(super) fn record_possible_creation_kind(
        &mut self,
        key: (String, String),
        kind: SchemaRelationKind,
    ) {
        let kinds = self.possible_creation_kinds.entry(key).or_default();
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
}

fn is_table(kind: SchemaRelationKind) -> bool {
    matches!(
        kind,
        SchemaRelationKind::Table
            | SchemaRelationKind::PartitionedTable
            | SchemaRelationKind::ForeignTable
    )
}
