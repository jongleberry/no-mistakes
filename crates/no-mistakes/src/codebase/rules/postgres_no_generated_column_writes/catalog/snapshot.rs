use super::live::{LiveColumn, LiveTable, LiveTables};
use crate::codebase::postgres::idents::{
    parse_relation_identity, relation_part_key, relation_suffix_key,
};
use crate::codebase::postgres::{SchemaCatalog, SqlSchemaFileFacts, SqlTableSchemaEvent};
use std::collections::BTreeSet;

pub(crate) struct SnapshotTables<'a> {
    tables: LiveTables<'a>,
    bare_aliases: Vec<String>,
}

impl<'a> SnapshotTables<'a> {
    pub(crate) fn new(catalog: &'a SchemaCatalog) -> Self {
        let schema = catalog.declared_schema().map(relation_part_key);
        let mut tables = LiveTables::new();
        let mut bare_aliases = Vec::new();
        for table in catalog.tables() {
            let Some(mut key) = parse_relation_identity(&table.name) else {
                continue;
            };
            if let Some(schema) = schema.as_deref().filter(|_| relation_suffix_key(&key) == key) {
                bare_aliases.push(key.clone());
                key = format!("{schema}.{key}");
            }
            let columns = table
                .columns
                .iter()
                .map(|column| LiveColumn {
                    name: column.name.as_str(),
                    generated: column.generated.is_some(),
                })
                .collect();
            tables.insert(
                key,
                LiveTable {
                    name: table.name.as_str(),
                    columns,
                    complete: true,
                    ordered: table.columns.iter().enumerate().all(|(index, column)| {
                        column.ordinal_position as usize == index + 1
                    }),
                    temporary: false,
                },
            );
        }
        Self { tables, bare_aliases }
    }

    pub(crate) fn overlay(&self, tables: &mut LiveTables<'a>) {
        for bare in &self.bare_aliases {
            tables.remove(bare);
        }
        tables.extend(self.tables.clone());
    }

    pub(crate) fn untouched(mut self, schema: &[&SqlSchemaFileFacts]) -> LiveTables<'a> {
        let touched: BTreeSet<_> = schema
            .iter()
            .flat_map(|file| &file.table_events)
            .filter_map(|event| match event {
                SqlTableSchemaEvent::Create { temporary: true, .. } => None,
                SqlTableSchemaEvent::Create { relation_key, .. }
                | SqlTableSchemaEvent::AddColumn { relation_key, .. }
                | SqlTableSchemaEvent::Drop { relation_key, .. } => Some(relation_key.as_str()),
            })
            .collect();
        let suffixes: BTreeSet<_> = touched.iter().map(|key| relation_suffix_key(key)).collect();
        self.tables.retain(|key, _| {
            let bare = relation_suffix_key(key);
            if bare == key {
                !suffixes.contains(bare)
            } else {
                !touched.contains(key.as_str()) && !touched.contains(bare)
            }
        });
        self.tables
    }
}
