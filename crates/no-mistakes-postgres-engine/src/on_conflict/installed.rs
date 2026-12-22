use std::path::{Path, PathBuf};

use super::catalog_schema::relation_key;
use super::catalog_triggers::target_and_ancestor_keys;
use crate::catalog::SchemaCatalog;
use no_mistakes_postgres_sql::statement_facts::SqlTriggerFact;

struct Interval<'a> {
    fact: &'a SqlTriggerFact,
    start: usize,
    end: usize,
}

/// Application-scoped installation intervals, grouped by target table.
/// Queries borrow facts without rebuilding or cloning the trigger catalog.
pub struct InstalledTriggers<'a> {
    schema_catalog: Option<&'a SchemaCatalog>,
    positions: Vec<(PathBuf, (usize, usize))>,
    tables: crate::fx::FxHashMap<String, Vec<Interval<'a>>>,
}

impl<'a> InstalledTriggers<'a> {
    pub fn new(triggers: &'a [SqlTriggerFact]) -> Self {
        Self::with_schema_catalog(triggers, None)
    }

    pub fn with_schema_catalog(
        triggers: &'a [SqlTriggerFact],
        schema_catalog: Option<&'a SchemaCatalog>,
    ) -> Self {
        let mut events: Vec<_> = triggers
            .iter()
            .filter(|trigger| !trigger.source_path.as_os_str().is_empty())
            .collect();
        events.sort_by(|left, right| {
            left.source_path
                .cmp(&right.source_path)
                .then((left.line, left.column).cmp(&(right.line, right.column)))
                .then(left.removed.cmp(&right.removed))
        });
        if let Some(observer) =
            crate::hooks::current_observer().filter(|observer| observer.verbose())
        {
            observer.increment("postgres.trigger.timeline_builds", 1);
            observer.increment("postgres.trigger.timeline_events", events.len() as u64);
        }
        let mut prepared = Self {
            schema_catalog,
            positions: Vec::with_capacity(events.len()),
            tables: crate::fx::FxHashMap::default(),
        };
        let mut active: crate::fx::FxHashMap<String, crate::fx::FxHashMap<String, usize>> =
            Default::default();
        for fact in triggers
            .iter()
            .filter(|fact| fact.source_path.as_os_str().is_empty() && !fact.removed)
        {
            let table = relation_key(&fact.catalog_table, &fact.table, schema_catalog);
            let intervals = prepared.tables.entry(table.clone()).or_default();
            active
                .entry(fact.name.clone())
                .or_default()
                .insert(table, intervals.len());
            intervals.push(Interval {
                fact,
                start: 0,
                end: usize::MAX,
            });
        }
        for (index, event) in events.into_iter().enumerate() {
            let position = index + 1;
            prepared
                .positions
                .push((event.source_path.clone(), (event.line, event.column)));
            let name = event.name.clone();
            let table = relation_key(&event.catalog_table, &event.table, schema_catalog);
            let named = active.entry(name).or_default();
            if event.removed && table.is_empty() {
                for (table, slot) in named.drain() {
                    prepared.tables.get_mut(&table).unwrap()[slot].end = position;
                }
                continue;
            }
            let intervals = prepared.tables.entry(table.clone()).or_default();
            if let Some(slot) = named.remove(&table) {
                intervals[slot].end = position;
            }
            if !event.removed {
                named.insert(table, intervals.len());
                intervals.push(Interval {
                    fact: event,
                    start: position,
                    end: usize::MAX,
                });
            }
        }
        prepared
    }

    pub fn final_state(&self) -> impl Iterator<Item = &SqlTriggerFact> {
        self.tables
            .values()
            .flatten()
            .filter(|interval| interval.end == usize::MAX)
            .map(|interval| interval.fact)
    }

    pub fn at(
        &self,
        path: &Path,
        location: (usize, usize),
        table: &str,
    ) -> impl Iterator<Item = &SqlTriggerFact> + Clone {
        self.at_relation(path, location, "", table)
    }

    pub(super) fn at_relation(
        &self,
        path: &Path,
        location: (usize, usize),
        catalog_table: &str,
        table: &str,
    ) -> impl Iterator<Item = &SqlTriggerFact> + Clone {
        // SQL include patterns may select .psql or extensionless migrations.
        // Embedded extraction only produces these JavaScript/TypeScript types.
        let embedded = matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("js" | "ts" | "mjs" | "mts" | "cjs" | "cts" | "tsx" | "jsx")
        );
        let position = if embedded {
            self.positions.len()
        } else {
            self.positions
                .partition_point(|(event_path, event_location)| {
                    event_path.as_path() < path
                        || (event_path == path && *event_location < location)
                })
        };
        let keys = target_and_ancestor_keys(catalog_table, table, self.schema_catalog);
        keys.into_iter().flat_map(move |(key, is_direct)| {
            self.tables
                .get(&key)
                .into_iter()
                .flatten()
                .filter(move |interval| {
                    (is_direct || interval.fact.for_each_row)
                        && interval.start <= position
                        && position < interval.end
                })
                .map(|interval| interval.fact)
        })
    }
}
