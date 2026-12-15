use super::{creation_key, LiveTables, MigrationChanges, SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_engine::generated_replay as replay;
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::BTreeSet;

// Undo definite namespace changes before resolving unqualified mutations.
// A skipped guarded move is indistinguishable from a pre-existing destination.
pub(super) fn initial_names<'a>(
    reversed: impl Iterator<Item = (&'a SqlSchemaFileFacts, &'a SqlTableSchemaEvent)>,
    catalog: &LiveTables<'_>,
    namespace: Option<&str>,
) -> (BTreeSet<String>, Vec<bool>) {
    let mut names: BTreeSet<_> = catalog.keys().cloned().collect();
    // Track possible guarded paths separately so they cannot bind later DDL.
    let mut possible = BTreeSet::new();
    let mut guarded = Vec::new();
    for (file, event) in reversed {
        let mut reaches_destination = false;
        match event {
            SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                if_exists: false,
                ..
            } => {
                let scope = event
                    .search_path()
                    .or_else(|| file.search_path_before(event.position()));
                // An ordered lookup cannot be reconstructed from surviving peers alone.
                if relation_suffix_key(relation_key) == relation_key
                    && matches!(scope, Some(SqlCreationNamespace::Ordered(_)))
                {
                    guarded.push(false);
                    continue;
                }
                if let Some((source, destination)) =
                    identities(relation_key, schema, scope, namespace, &names, false)
                {
                    names.remove(&destination);
                    names.insert(source);
                }
            }
            SqlTableSchemaEvent::SetSchema {
                relation_key,
                schema,
                if_exists: true,
                ..
            } => {
                let scope = event
                    .search_path()
                    .or_else(|| file.search_path_before(event.position()));
                if let Some((source, destination)) =
                    identities(relation_key, schema, scope, namespace, &names, true)
                {
                    if names.contains(&destination) || possible.contains(&destination) {
                        possible.insert(source);
                        reaches_destination = true;
                    }
                }
            }
            SqlTableSchemaEvent::Create {
                relation_key,
                creation_namespace,
                temporary: false,
                if_not_exists: false,
                ..
            } => {
                let key = creation_key(relation_key, creation_namespace, namespace);
                possible.remove(key.as_ref());
                names.remove(key.as_ref());
            }
            _ => {}
        }
        guarded.push(reaches_destination);
    }
    guarded.reverse();
    (names, guarded)
}

pub(super) fn identities(
    relation: &str,
    schema: &str,
    scope: Option<&SqlCreationNamespace>,
    namespace: Option<&str>,
    names: &BTreeSet<String>,
    guarded: bool,
) -> Option<(String, String)> {
    let destination = replay::move_destination(relation, schema);
    let mut source = replay::move_target(scope, namespace, relation, guarded, |key| {
        names.contains(key)
    })?
    .into_owned();
    if source == relation && relation_suffix_key(relation) == relation && !names.contains(relation)
    {
        source = format!("{}.{relation}", namespace?);
    }
    Some((source, destination))
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn absent(&self, key: &str) -> bool {
        !self.refills.contains_key(key)
            && (self.vacated.contains(key) || self.was_dropped(key, None))
    }

    pub(super) fn pending(&mut self, end: &'a SqlTableSchemaEvent, source: String) {
        let start = self.refills.get(&source).copied();
        self.pending_sources.push(super::PendingMove {
            start,
            end: super::super::super::live::Boundary::Move(end),
            source,
            restore: None,
        });
    }

    pub(super) fn record_move(
        &mut self,
        (ordinal, event): (usize, &'a SqlTableSchemaEvent),
        (source, destination): (String, String),
        (guarded, renamed): (
            bool,
            Option<&'a no_mistakes_postgres_sql::schema_state::SqlSchemaEvent>,
        ),
        possible: bool,
        visible: &mut BTreeSet<String>,
    ) {
        if (guarded && source == destination)
            || (source != destination
                && visible.contains(&source)
                && self
                    .exact
                    .get(&destination)
                    .is_some_and(|history| history.recreated && !history.table_dropped))
        {
            return;
        }
        // The final destination alone cannot prove that IF EXISTS found a source.
        if guarded
            && (self.possible_drops.contains(&source)
                || !self.exact.get(&source).is_some_and(|history| {
                    (history.recreated || history.moved_here) && !history.table_dropped
                }))
        {
            if !self.absent(&source) {
                // A guarded move can refill a vacated name only from this point on.
                if self.absent(&destination) {
                    self.refills.insert(destination.clone(), event);
                }
                if visible.contains(&destination) || possible {
                    self.pending(event, source);
                }
            }
            return;
        }
        self.possible_drops.remove(&source);
        self.possible_drops.remove(&destination);
        self.refills.remove(&source);
        self.refills.remove(&destination);
        let mut history = self.exact.remove(&source).unwrap_or_default();
        history.moved_here = true;
        visible.remove(&source);
        visible.insert(destination.clone());
        // Track column lifetimes under the name the final catalog will supply.
        // Guarded CREATE can reuse the source, but it is not a second table
        // when matching bare column histories against the final catalog.
        if source != destination {
            self.cleared.insert(source.clone(), ordinal);
            self.vacated.insert(source.clone());
            // An incoming transfer also ends the old occupant's lifetime.
            self.cleared.insert(destination.clone(), ordinal);
        }
        self.vacated.remove(&destination);
        self.exact.insert(destination.clone(), history);
        self.moves.push((source, destination, renamed));
    }

    pub(in super::super) fn rewind_moves(&self, tables: &mut LiveTables<'a>) {
        // A surviving destination cannot prove which source existed before the move.
        tables.pending_sources.clone_from(&self.pending_sources);
        // Undo the identity changes only after removing later column additions.
        for (source, destination, delayed) in self.moves.iter().rev() {
            if let Some(table) = tables.relations.remove(destination) {
                if let Some(end) = delayed {
                    // A rename can reuse an ordinary table's name. Expose the
                    // final columns when the new lifetime begins.
                    tables.pending_sources.push(super::PendingMove {
                        start: None,
                        end: super::super::super::live::Boundary::Rename(end),
                        source: source.clone(),
                        restore: Some(Box::new(table)),
                    });
                } else {
                    tables.relations.insert(source.clone(), table);
                }
            }
        }
    }
}

pub(super) type Transfer<'a> = (
    String,
    String,
    Option<&'a no_mistakes_postgres_sql::schema_state::SqlSchemaEvent>,
);
