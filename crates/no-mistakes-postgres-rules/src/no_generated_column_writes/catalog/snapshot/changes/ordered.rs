use super::{LiveTables, MigrationChanges, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

use no_mistakes_postgres_sql::idents::relation_part_key;
use no_mistakes_postgres_sql::schema_state::{SqlSchemaEventKind, SqlSchemaTableMutation};

pub(super) struct Transfers {
    departures: BTreeMap<String, usize>,
    renames: BTreeMap<String, usize>,
    arrivals: BTreeMap<String, usize>,
}

impl Transfers {
    pub(super) fn collect(files: &[&super::SqlSchemaFileFacts]) -> Self {
        let mut renames = BTreeMap::<String, usize>::new();
        let mut arrivals = BTreeMap::new();
        let mut last = BTreeMap::new();
        let mut offset = 0;
        for file in files {
            for (ordinal, event) in file.table_events.iter().enumerate() {
                match event {
                    SqlTableSchemaEvent::SetSchema {
                        relation_key,
                        schema,
                        ..
                    } => {
                        let key = format!(
                            "{}.{}",
                            relation_part_key(schema),
                            relation_suffix_key(relation_key)
                        );
                        arrivals.insert(key, offset + ordinal);
                    }
                    SqlTableSchemaEvent::Create { relation_key, .. } => {
                        arrivals.insert(relation_key.clone(), offset + ordinal);
                    }
                    _ => {}
                }
                if let SqlTableSchemaEvent::SetSchema { relation_key, .. }
                | SqlTableSchemaEvent::Drop { relation_key, .. } = event
                {
                    last.insert(relation_key.clone(), offset + ordinal);
                }
            }
            // Renames are schema events. Place each one between the surrounding
            // table events without advancing the table history ordinal.
            for event in &file.schema_events {
                let SqlSchemaEventKind::AlterTable {
                    table,
                    mutation: SqlSchemaTableMutation::RenameTable { new },
                    ..
                } = &event.kind
                else {
                    continue;
                };
                let bare = relation_part_key(&table.name);
                let key = match &table.schema {
                    Some(schema) => format!("{}.{bare}", relation_part_key(schema)),
                    None => bare,
                };
                let before = file.table_events.partition_point(|item| {
                    (item.execution_position(), item.source_order())
                        < (event.execution_position(), event.source_order.as_slice())
                });
                let arrival = renames.entry(relation_part_key(new)).or_default();
                *arrival = (*arrival).max(offset + before);
                let entry = last.entry(key).or_default();
                *entry = (*entry).max(offset + before);
            }
            offset += file.table_events.len();
        }
        Self {
            departures: last,
            renames,
            arrivals,
        }
    }

    // A final table at a cleared destination proves a guarded move ran
    // only when no later statement could have supplied that table.
    pub(super) fn last_arrival(&self, key: &str, ordinal: usize, catalog: &LiveTables<'_>) -> bool {
        // Renames fall between table ordinals. A rename just before this
        // move can already have refilled a previously cleared destination.
        let cleared = self.departures.get(key);
        catalog.contains_key(key)
            && self
                .renames
                .get(relation_suffix_key(key))
                .is_none_or(|at| cleared.is_some_and(|drop| at <= drop && *drop < ordinal))
            && [key, relation_suffix_key(key)]
                .iter()
                .all(|name| self.arrivals.get(*name).is_none_or(|last| *last <= ordinal))
    }

    // An established source missing at the end must leave now if no later
    // statement could remove it. Bare departures may affect any namesake.
    pub(super) fn required(&self, key: &str, ordinal: usize, catalog: &LiveTables<'_>) -> bool {
        !catalog.contains_key(key)
            && [key, relation_suffix_key(key)].iter().all(|name| {
                self.departures
                    .get(*name)
                    .is_none_or(|last| *last <= ordinal)
            })
    }
}

impl MigrationChanges<'_> {
    // A surviving peer is not evidence that the earlier path entries
    // were absent before this move. A replayed CREATE establishes the source.
    pub(super) fn ordered_candidates(
        &self,
        relation: &str,
        scope: Option<&SqlCreationNamespace>,
        visible: &BTreeSet<String>,
        must_leave: bool,
        (source, destination): &(String, String),
    ) -> Option<Vec<String>> {
        let Some(SqlCreationNamespace::Ordered(path)) = scope else {
            return None;
        };
        if relation_suffix_key(relation) != relation || !visible.contains(destination) {
            return None;
        }
        // A previous move or CREATE proves presence, but only a vacated or
        // dropped earlier binding proves that lookup reaches this source.
        let earlier: Vec<_> = path
            .iter()
            .map(|schema| format!("{schema}.{relation}"))
            .take_while(|key| key != source)
            .filter(|key| !self.absent(key))
            .collect();
        let established = self.exact.get(source).is_some_and(|history| {
            (history.recreated || history.moved_here) && !history.table_dropped
        });
        (!established || (!must_leave && !earlier.is_empty())).then_some(earlier)
    }

    pub(super) fn retire_drop(
        &mut self,
        scope: Option<&SqlCreationNamespace>,
        key: &str,
        event: &SqlTableSchemaEvent,
        visible: &BTreeSet<String>,
    ) {
        self.possible_drops.remove(key);
        if self.refills.remove(key).is_none() {
            return;
        }
        let (
            SqlTableSchemaEvent::Drop { relation_key, .. },
            Some(SqlCreationNamespace::Ordered(path)),
        ) = (event, scope)
        else {
            return;
        };
        if relation_suffix_key(relation_key) != relation_key {
            return;
        }
        // When the refill skipped, the same DROP can reach the first survivor.
        // Its guarded replacement cannot supply metadata for pre-drop writes.
        if let Some(fallback) = path
            .iter()
            .map(|schema| format!("{schema}.{relation_key}"))
            .skip_while(|candidate| candidate != key)
            .skip(1)
            .find(|candidate| visible.contains(candidate))
        {
            self.possible_drops.insert(fallback);
        }
    }

    pub(super) fn drop_candidate(
        &self,
        event: &SqlTableSchemaEvent,
        scope: Option<&SqlCreationNamespace>,
        key: &str,
    ) -> bool {
        let (
            SqlTableSchemaEvent::Drop { relation_key, .. },
            Some(SqlCreationNamespace::Ordered(path)),
        ) = (event, scope)
        else {
            return false;
        };
        // An earlier unresolved binding could intercept the drop.
        self.refills.contains_key(key)
            && path
                .iter()
                .map(|schema| format!("{schema}.{relation_key}"))
                .take_while(|name| name != key)
                .all(|name| self.absent(&name))
    }
}
