use super::super::live::{ordered_schema, LiveTable, LiveTables};
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::{BTreeMap, BTreeSet};

mod targets;
use targets::{creation_key, permanent_target};

#[derive(Default)]
pub(super) struct MigrationChanges<'a> {
    exact: BTreeMap<String, TableChanges<'a>>,
    guarded_creates: BTreeSet<String>,
}

#[derive(Default)]
struct TableChanges<'a> {
    recreated: bool,
    added: BTreeMap<&'a str, Addition>,
    table_dropped: bool,
    dropped_preexisting: BTreeSet<&'a str>,
    // Whether the first drop could remove a column that predates the migrations.
    first_drop: BTreeMap<&'a str, bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Addition {
    Required,
    GuardedOrdinary,
    GuardedGenerated,
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn collect(
        schema: &[&'a SqlSchemaFileFacts],
        namespace: Option<&str>,
        catalog: &LiveTables<'_>,
    ) -> Self {
        let mut changes = Self::default();
        let mut temporary = BTreeSet::new();
        let ordered = ordered_schema(schema);
        for file in ordered {
            for event in &file.table_events {
                if let SqlTableSchemaEvent::Create {
                    relation_key,
                    creation_namespace,
                    temporary: false,
                    if_not_exists: true,
                    ..
                } = event
                {
                    if !relation_key.starts_with("pg_temp.") {
                        changes.guarded_creates.insert(
                            creation_key(relation_key, creation_namespace, namespace).into_owned(),
                        );
                    }
                }
                let scope = event
                    .search_path()
                    .or_else(|| file.search_path_before(event.position()));
                if let Some(key) = permanent_target(
                    event,
                    scope,
                    namespace,
                    &mut temporary,
                    |key| {
                        catalog.contains_key(key)
                            || changes
                                .exact
                                .get(key)
                                .is_some_and(|table| table.recreated && !table.table_dropped)
                    },
                    |key| changes.was_dropped(key, namespace),
                ) {
                    changes
                        .exact
                        .entry(key.into_owned())
                        .or_default()
                        .record(event);
                }
            }
        }
        changes
    }

    pub(super) fn was_dropped(&self, key: &str, namespace: Option<&str>) -> bool {
        let dropped = |key| self.exact.get(key).is_some_and(|table| table.table_dropped);
        dropped(key)
            || namespace.is_some_and(|ns| {
                let bare = relation_suffix_key(key);
                bare != key && key == format!("{ns}.{bare}") && dropped(bare)
            })
    }

    pub(super) fn qualified_keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.exact
            .keys()
            .map(String::as_str)
            .chain(self.guarded_creates.iter().map(String::as_str))
            .filter(|key| relation_suffix_key(key) != *key)
    }

    pub(super) fn has_guarded_create(&self, key: &str) -> bool {
        self.guarded_creates.contains(key)
            || self.guarded_creates.contains(relation_suffix_key(key))
    }

    pub(super) fn restore_baseline(
        &self,
        key: &str,
        table: &mut LiveTable<'a>,
        unique_suffix: bool,
    ) -> bool {
        let bare = relation_suffix_key(key);
        self.exact
            .get(key)
            .filter(|_| bare != key || unique_suffix)
            .into_iter()
            .chain(
                self.exact
                    .get(bare)
                    .filter(|_| unique_suffix && bare != key),
            )
            .all(|changes| changes.restore(table))
    }
}

impl<'a> TableChanges<'a> {
    fn record(&mut self, event: &'a SqlTableSchemaEvent) {
        if self.table_dropped && !matches!(event, SqlTableSchemaEvent::Create { .. }) {
            return;
        }
        match event {
            SqlTableSchemaEvent::AddColumn {
                column,
                if_not_exists,
                ..
            } => {
                if *if_not_exists {
                    let addition = if column.is_generated {
                        Addition::GuardedGenerated
                    } else {
                        Addition::GuardedOrdinary
                    };
                    self.added.entry(&column.name).or_insert(addition);
                } else {
                    self.added.insert(&column.name, Addition::Required);
                }
            }
            SqlTableSchemaEvent::DropColumn { columns, .. } => {
                for name in columns.iter().map(String::as_str) {
                    let may_predate = self.added.remove(name) != Some(Addition::Required);
                    self.first_drop.entry(name).or_insert(may_predate);
                    self.dropped_preexisting.extend(may_predate.then_some(name));
                }
            }
            SqlTableSchemaEvent::Create { .. } => {
                self.recreated = true;
                self.table_dropped = false;
            }
            SqlTableSchemaEvent::Drop { .. } => self.table_dropped = true,
        }
    }

    fn restore(&self, table: &mut LiveTable<'a>) -> bool {
        if self.recreated {
            return false;
        }
        if let Some(order) = table.catalog_order.as_mut() {
            let map = std::sync::Arc::make_mut(order);
            for name in self.first_drop.keys() {
                map.remove(name);
            }
        }
        for &name in &self.dropped_preexisting {
            table.unreplayed_drops.entry(name).or_default();
        }
        table.columns.retain_mut(|column| {
            let Some(addition) = self.added.get(column.name) else {
                return true;
            };
            let first_drop = self.first_drop.get(column.name);
            if *addition == Addition::Required || first_drop.is_some() {
                if let Some(pending) = table.unreplayed_drops.get_mut(column.name) {
                    *pending |= first_drop == Some(&true)
                        && *addition == Addition::GuardedGenerated
                        && column.generated;
                }
                return false;
            }
            if column.generated_after_guard.is_none()
                && !(column.generated && *addition == Addition::GuardedOrdinary)
            {
                column.generated_after_guard = Some(std::mem::take(&mut column.generated));
            }
            true
        });
        true
    }
}
