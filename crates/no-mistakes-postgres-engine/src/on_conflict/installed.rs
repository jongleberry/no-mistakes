use std::path::{Path, PathBuf};

use super::catalog_schema::relation_key;
use super::catalog_triggers::{partition_descendants, target_and_ancestor_keys};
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
        let descendants = partition_descendants(schema_catalog);
        let mut active: crate::fx::FxHashMap<String, crate::fx::FxHashMap<String, usize>> =
            Default::default();
        for fact in triggers
            .iter()
            .filter(|fact| fact.source_path.as_os_str().is_empty() && !fact.removed)
        {
            let table = relation_key(&fact.catalog_table, &fact.table, schema_catalog);
            let name = trigger_name_key(&fact.name, schema_catalog.is_some());
            let intervals = prepared.tables.entry(table.clone()).or_default();
            active
                .entry(name)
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
            let name = trigger_name_key(&event.name, schema_catalog.is_some());
            let table = relation_key(&event.catalog_table, &event.table, schema_catalog);
            let named = active.entry(name).or_default();
            if event.removed && table.is_empty() {
                for (table, slot) in named.drain() {
                    prepared.tables.get_mut(&table).unwrap()[slot].end = position;
                }
                continue;
            }
            let prev_was_row = named.remove(&table).map(|slot| {
                let interval = &mut prepared.tables.get_mut(&table).unwrap()[slot];
                interval.end = position;
                interval.fact.for_each_row
            });
            let end_descendant_copies = if event.removed {
                prev_was_row != Some(false)
            } else {
                event.for_each_row || prev_was_row == Some(true)
            };
            if end_descendant_copies {
                for child in descendants.get(&table).into_iter().flatten() {
                    let is_row = named
                        .get(child)
                        .is_some_and(|&slot| prepared.tables[child][slot].fact.for_each_row);
                    if is_row {
                        if let Some(slot) = named.remove(child) {
                            prepared.tables.get_mut(child).unwrap()[slot].end = position;
                        }
                    }
                }
            }
            if !event.removed {
                let intervals = prepared.tables.entry(table.clone()).or_default();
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
        let exact_case = self.schema_catalog.is_some();
        let mut seen_rows = crate::fx::FxHashSet::default();
        let mut matched = Vec::new();
        for (key, is_direct) in keys {
            for interval in self.tables.get(&key).into_iter().flatten() {
                if !(is_direct || interval.fact.for_each_row)
                    || interval.start > position
                    || position >= interval.end
                {
                    continue;
                }
                if interval.fact.for_each_row
                    && !seen_rows.insert(trigger_name_key(&interval.fact.name, exact_case))
                {
                    continue;
                }
                matched.push(interval.fact);
            }
        }
        matched.into_iter()
    }
}

fn trigger_name_key(name: &str, exact_case: bool) -> String {
    if exact_case {
        name.to_owned()
    } else {
        name.to_ascii_lowercase()
    }
}
