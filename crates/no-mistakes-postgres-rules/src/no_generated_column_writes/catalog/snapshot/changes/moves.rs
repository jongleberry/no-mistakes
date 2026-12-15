use super::{creation_key, LiveTables, MigrationChanges, SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::BTreeSet;
use crate::codebase::postgres::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

// Undo definite namespace changes before resolving unqualified mutations.
// A skipped guarded move is indistinguishable from a pre-existing destination.
pub(super) fn initial_names<'a>(
    reversed: impl Iterator<Item = (&'a SqlSchemaFileFacts, &'a SqlTableSchemaEvent)>,
    catalog: &LiveTables<'_>,
    namespace: Option<&str>,
) -> BTreeSet<String> {
    let mut names: BTreeSet<_> = catalog.keys().cloned().collect();
    for (file, event) in reversed {
        match event {
            SqlTableSchemaEvent::SetSchema { relation_key, schema, if_exists: false, .. } => {
                let scope = event.search_path().or_else(|| file.search_path_before(event.position()));
                // An ordered lookup cannot be reconstructed from surviving peers alone.
                if relation_suffix_key(relation_key) == relation_key
                    && matches!(scope, Some(SqlCreationNamespace::Ordered(_))) {
                    continue;
                }
                if let Some((source, destination)) = identities(relation_key, schema, scope, namespace, &names) {
                    names.remove(&destination);
                    names.insert(source);
                }
            }
            SqlTableSchemaEvent::Create {
                relation_key, creation_namespace, temporary: false, if_not_exists: false, ..
            } => {
                names.remove(creation_key(relation_key, creation_namespace, namespace).as_ref());
            }
            _ => {}
        }
    }
    names
}

pub(super) fn identities(
    relation: &str,
    schema: &str,
    scope: Option<&SqlCreationNamespace>,
    namespace: Option<&str>,
    names: &BTreeSet<String>,
) -> Option<(String, String)> {
    let bare = relation_suffix_key(relation);
    let destination = format!("{}.{bare}", relation_part_key(schema));
    let source = if bare != relation {
        relation.to_owned()
    } else if let Some(SqlCreationNamespace::Ordered(path)) = scope {
        path.iter().map(|name| format!("{name}.{bare}"))
            .find(|key| key != &destination && names.contains(key))?
    } else {
        let owner = scope.map_or(namespace, |path| path.schema(namespace))?;
        format!("{owner}.{bare}")
    };
    Some((source, destination))
}

impl MigrationChanges<'_> {
    pub(super) fn record_move(
        &mut self,
        (source, destination): (String, String),
        guarded: bool,
        visible: &mut BTreeSet<String>,
    ) {
        // The final destination alone cannot prove that IF EXISTS found a source.
        if guarded && !self.exact.get(&source).is_some_and(|history| {
            history.recreated && !history.table_dropped
        }) {
            return;
        }
        // Bind the pre-move bare history while the source is still visible.
        // A later bare DROP can skip or refer to a different relation.
        let bare = relation_suffix_key(&source);
        let mut history = self.exact.remove(&source).unwrap_or_default();
        if visible.contains(&source)
            && !visible.iter().any(|key| key != &source && relation_suffix_key(key) == bare)
            && self.exact.get(bare).is_some_and(|alias| !alias.table_dropped)
        {
            if let Some(alias) = self.exact.remove(bare) {
                history = history.with_alias(&alias, true);
            }
        }
        visible.remove(&source);
        visible.insert(destination.clone());
        // Track column lifetimes under the name the final catalog will supply.
        // Guarded CREATE can reuse the source, but it is not a second table
        // when matching bare column histories against the final catalog.
        self.vacated.insert(source.clone());
        self.vacated.remove(&destination);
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
