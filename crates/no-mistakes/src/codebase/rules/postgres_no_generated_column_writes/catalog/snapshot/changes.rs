use super::super::live::LiveTable;
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::BTreeMap;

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
        for event in schema.iter().flat_map(|file| &file.table_events) {
            let key = match event {
                SqlTableSchemaEvent::Create {
                    temporary: true, ..
                } => continue,
                SqlTableSchemaEvent::Create { relation_key, .. }
                | SqlTableSchemaEvent::AddColumn { relation_key, .. }
                | SqlTableSchemaEvent::Drop { relation_key, .. } => relation_key.as_str(),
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

    pub(super) fn restore_baseline(&self, key: &str, table: &mut LiveTable<'_>) -> bool {
        let bare = relation_suffix_key(key);
        if bare == key {
            return self
                .by_suffix
                .get(bare)
                .is_none_or(|changes| changes.restore(table));
        }
        [self.exact.get(key), self.exact.get(bare)]
            .into_iter()
            .flatten()
            .all(|changes| changes.restore(table))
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
                .and_modify(|conditional| *conditional |= *if_not_exists)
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
            table.complete = false;
            column.generated = false;
            true
        });
        true
    }
}
