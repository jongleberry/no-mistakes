use super::super::live::{ordered_schema, LiveTable};
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct MigrationChanges<'a> {
    exact: BTreeMap<&'a str, TableChanges<'a>>,
    by_suffix: BTreeMap<&'a str, TableChanges<'a>>,
}

#[derive(Default)]
struct TableChanges<'a> {
    recreated: bool,
    added: BTreeMap<&'a str, bool>,
}

impl<'a> MigrationChanges<'a> {
    pub(super) fn collect(schema: &[&'a SqlSchemaFileFacts]) -> Self {
        let mut changes = Self::default();
        let mut temporary = BTreeSet::new();
        for event in ordered_schema(schema)
            .into_iter()
            .flat_map(|file| &file.table_events)
        {
            let Some(key) = permanent_target(event, &mut temporary) else {
                continue;
            };
            changes.exact.entry(key).or_default().record(event);
            changes
                .by_suffix
                .entry(relation_suffix_key(key))
                .or_default()
                .record(event);
        }
        changes
    }

    pub(super) fn restore_baseline(
        &self,
        key: &str,
        table: &mut LiveTable<'_>,
        unique_suffix: bool,
    ) -> bool {
        let bare = relation_suffix_key(key);
        if bare == key {
            return self
                .by_suffix
                .get(bare)
                .is_none_or(|changes| changes.restore(table));
        }
        self.exact
            .get(key)
            .into_iter()
            .chain(self.exact.get(bare).filter(|_| unique_suffix))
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
        if let SqlTableSchemaEvent::AddColumn {
            column,
            if_not_exists,
            ..
        } = event
        {
            self.added
                .entry(&column.name)
                .and_modify(|conditional| *conditional &= *if_not_exists)
                .or_insert(*if_not_exists);
        } else {
            self.recreated = true;
        }
    }

    fn restore(&self, table: &mut LiveTable<'_>) -> bool {
        if self.recreated {
            return false;
        }
        table.columns.retain_mut(|column| {
            let Some(conditional) = self.added.get(column.name) else {
                return true;
            };
            if !conditional {
                return false;
            }
            table.ordered = false;
            if column.generated_after_guard.is_none() {
                column.generated_after_guard = Some(std::mem::take(&mut column.generated));
            }
            true
        });
        true
    }
}
