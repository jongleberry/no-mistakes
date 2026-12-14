use super::{LiveTables, MigrationChanges};
use crate::codebase::postgres::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

impl MigrationChanges<'_> {
    pub(super) fn record_move(
        &mut self,
        relation: &str,
        schema: &str,
        guarded: bool,
        scope: Option<&SqlCreationNamespace>,
        namespace: Option<&str>,
    ) {
        let bare = relation_suffix_key(relation);
        let source = if bare == relation {
            let Some(owner) = scope.map_or(namespace, |path| path.schema(namespace)) else {
                return;
            };
            format!("{owner}.{bare}")
        } else {
            relation.to_owned()
        };
        // The final destination alone cannot prove that IF EXISTS found a source.
        if guarded && !self.exact.get(&source).is_some_and(|history| {
            history.recreated && !history.table_dropped
        }) {
            return;
        }
        let destination = format!("{}.{bare}", relation_part_key(schema));
        // Track column lifetimes under the name the final catalog will supply.
        let history = self.exact.remove(&source).unwrap_or_default();
        self.exact.insert(destination.clone(), history);
        self.moves.push((source, destination));
    }

    pub(in super::super) fn rewind_moves(&self, tables: &mut LiveTables<'_>) {
        // Undo the identity changes only after removing later column additions.
        for (source, destination) in self.moves.iter().rev() {
            if let Some(table) = tables.relations.remove(destination) {
                tables.relations.insert(source.clone(), table);
            }
        }
    }
}
