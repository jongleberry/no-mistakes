use super::super::live::{ordered_schema, LiveTable};
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct MigrationChanges<'a> {
    exact: BTreeMap<&'a str, TableChanges<'a>>,
    guarded_creates: BTreeSet<&'a str>,
}

#[derive(Default)]
struct TableChanges<'a> {
    recreated: bool,
    added: BTreeMap<&'a str, bool>,
    dropped_preexisting: BTreeSet<&'a str>,
    dropped: BTreeSet<&'a str>,
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn collect(schema: &[&'a SqlSchemaFileFacts]) -> Self {
        let mut changes = Self::default();
        let mut temporary = BTreeSet::new();
        for event in ordered_schema(schema)
            .into_iter()
            .flat_map(|file| &file.table_events)
        {
            if let SqlTableSchemaEvent::Create {
                relation_key,
                temporary: false,
                if_not_exists: true,
                ..
            } = event
            {
                if !relation_key.starts_with("pg_temp.") {
                    changes.guarded_creates.insert(relation_key.as_str());
                }
            }
            let Some(key) = permanent_target(event, &mut temporary) else {
                continue;
            };
            changes.exact.entry(key).or_default().record(event);
        }
        changes
    }

    pub(super) fn qualified_keys(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.exact
            .keys()
            .copied()
            .chain(self.guarded_creates.iter().copied())
            .filter(|key| relation_suffix_key(key) != *key)
    }

    pub(super) fn restore_baseline(
        &self,
        key: &str,
        table: &mut LiveTable<'_>,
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

fn permanent_target<'a>(
    event: &'a SqlTableSchemaEvent,
    temporary: &mut BTreeSet<&'a str>,
) -> Option<&'a str> {
    match event {
        SqlTableSchemaEvent::Create {
            relation_key,
            temporary: true,
            ..
        } => {
            temporary.insert(relation_suffix_key(relation_key));
            None
        }
        SqlTableSchemaEvent::Create {
            if_not_exists: true,
            ..
        } => None,
        SqlTableSchemaEvent::Create { relation_key, .. } => Some(relation_key),
        SqlTableSchemaEvent::AddColumn { relation_key, .. }
        | SqlTableSchemaEvent::DropColumn { relation_key, .. }
        | SqlTableSchemaEvent::Drop { relation_key, .. } => {
            let bare = relation_suffix_key(relation_key);
            let targets_temporary = relation_key.starts_with("pg_temp.")
                || (bare == relation_key && temporary.contains(bare));
            if !targets_temporary {
                return Some(relation_key);
            }
            if matches!(event, SqlTableSchemaEvent::Drop { .. }) {
                temporary.remove(bare);
            }
            None
        }
    }
}

impl<'a> TableChanges<'a> {
    fn record(&mut self, event: &'a SqlTableSchemaEvent) {
        match event {
            SqlTableSchemaEvent::AddColumn {
                column,
                if_not_exists,
                ..
            } => {
                self.added
                    .entry(&column.name)
                    .and_modify(|conditional| *conditional &= *if_not_exists)
                    .or_insert(*if_not_exists);
            }
            SqlTableSchemaEvent::DropColumn { columns, .. } => {
                for column in columns {
                    self.dropped.insert(column.as_str());
                    if self.added.remove(column.as_str()) != Some(false) {
                        self.dropped_preexisting.insert(column.as_str());
                    }
                }
            }
            SqlTableSchemaEvent::Create { .. } | SqlTableSchemaEvent::Drop { .. } => {
                self.recreated = true;
            }
        }
    }

    fn restore(&self, table: &mut LiveTable<'_>) -> bool {
        if self.recreated {
            return false;
        }
        table.unreplayed_drops.extend(
            self.dropped_preexisting
                .iter()
                .map(|name| (*name).to_owned()),
        );
        table.columns.retain_mut(|column| {
            let Some(conditional) = self.added.get(column.name) else {
                return true;
            };
            if !conditional || self.dropped.contains(column.name) {
                return false;
            }
            if column.generated_after_guard.is_none() {
                column.generated_after_guard = Some(std::mem::take(&mut column.generated));
            }
            true
        });
        true
    }
}
