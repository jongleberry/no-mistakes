use super::{LiveTables, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::relation_part_key;
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::schema_state::{
    SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
use std::collections::BTreeMap;

pub(super) struct Transfers<'a> {
    departures: BTreeMap<String, usize>,
    rename_arrivals: BTreeMap<String, Vec<(usize, &'a SqlSchemaEvent)>>,
    arrivals: BTreeMap<String, usize>,
}

impl<'a> Transfers<'a> {
    pub(super) fn collect(files: &[&'a super::SqlSchemaFileFacts]) -> Self {
        let mut rename_arrivals = BTreeMap::<String, Vec<_>>::new();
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
                let qualify = |name: &str| {
                    let bare = relation_part_key(name);
                    match &table.schema {
                        Some(schema) => format!("{}.{bare}", relation_part_key(schema)),
                        None => bare,
                    }
                };
                let key = qualify(&table.name);
                let before = file.table_events.partition_point(|item| {
                    (item.execution_position(), item.source_order())
                        < (event.execution_position(), event.source_order.as_slice())
                });
                let at = offset + before;
                // Only the new name can receive a replacement. A guarded
                // rename away from an already empty name cannot refill it.
                rename_arrivals
                    .entry(qualify(new))
                    .or_default()
                    .push((at, event));
                let entry = last.entry(key).or_default();
                *entry = (*entry).max(offset + before);
            }
            offset += file.table_events.len();
        }
        Self {
            departures: last,
            rename_arrivals,
            arrivals,
        }
    }

    pub(super) fn renamed(
        &self,
        source: &str,
        ordinal: usize,
        changes: &super::MigrationChanges<'_>,
    ) -> Option<&'a SqlSchemaEvent> {
        [source, relation_suffix_key(source)]
            .iter()
            .filter_map(|name| {
                let events = self.rename_arrivals.get(*name)?;
                let end = events.partition_point(|(at, _)| *at <= ordinal);
                events[..end].last()
            })
            .max_by_key(|(at, _)| *at)
            .filter(|(at, _)| changes.cleared.get(source).is_none_or(|clear| clear < at))
            .map(|(_, event)| *event)
    }

    // A final table at a cleared destination proves a guarded move ran
    // only when no later statement could have supplied that table.
    pub(super) fn proven(
        &self,
        (source, key): &(String, String),
        changes: &super::MigrationChanges<'_>,
        catalog: &LiveTables<'_>,
        ordinal: usize,
    ) -> bool {
        // Renames fall between table ordinals. A rename just before this
        // move can already have refilled a previously cleared destination.
        let cleared = changes.cleared.get(key);
        !changes.absent(source)
            && changes.absent(key)
            && catalog.contains_key(key)
            && [key.as_str(), relation_suffix_key(key)].iter().all(|name| {
                self.rename_arrivals
                    .get(*name)
                    .and_then(|events| events.last())
                    .is_none_or(|(at, _)| {
                        cleared.is_some_and(|clear| at <= clear && *clear < ordinal)
                    })
            })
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
