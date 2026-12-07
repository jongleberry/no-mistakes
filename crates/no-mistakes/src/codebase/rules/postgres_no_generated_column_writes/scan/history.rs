use super::super::catalog::LiveTables;
use super::CompiledOptions;
use crate::codebase::postgres::dml::GeneratedTableColumns;
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlStatementFileFacts};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Catalogs {
    pub(super) catalog: GeneratedTableColumns,
    pub(super) trigger: GeneratedTableColumns,
    pub(super) combined: GeneratedTableColumns,
    pub(super) known_tables: BTreeMap<String, bool>,
    pub(super) uncertain_tables: BTreeSet<String>,
    pub(super) known_visible: BTreeMap<String, String>,
}

impl Catalogs {
    pub(super) fn build(
        tables: &super::super::catalog::LiveTables<'_>,
        opts: &CompiledOptions,
    ) -> Self {
        let catalog =
            super::super::catalog::catalog_from_tables(tables, &opts.extra_generated_columns);
        let trigger = super::super::catalog::trigger_catalog_from_tables(
            tables,
            &opts.trigger_maintained_columns,
        );
        let mut combined = trigger.clone();
        combined.extend_from(&catalog);
        let known_tables = tables
            .iter()
            .map(|(name, table)| (name.clone(), table.is_complete()))
            .collect();
        let uncertain_tables = tables
            .iter()
            .filter(|(_, table)| table.creation_uncertain)
            .map(|(name, _)| name.clone())
            .collect();
        let known_visible = tables
            .iter()
            .filter(|(_, table)| table.visible_by_bare)
            .map(|(name, _)| {
                (
                    crate::codebase::postgres::idents::relation_suffix_key(name).to_owned(),
                    name.clone(),
                )
            })
            .collect();
        Self {
            catalog,
            trigger,
            combined,
            known_tables,
            uncertain_tables,
            known_visible,
        }
    }

    pub(super) fn known_complete(&self, name: &str) -> bool {
        self.relation_key(name)
            .and_then(|key| self.known_tables.get(&key))
            == Some(&true)
    }

    pub(super) fn uncertain_creation(&self, name: &str) -> bool {
        self.relation_key(name)
            .is_some_and(|key| self.uncertain_tables.contains(&key))
    }

    fn relation_key(&self, name: &str) -> Option<String> {
        let resolved = crate::codebase::postgres::idents::resolve_relation_key(
            self.known_tables.keys().map(String::as_str),
            name,
        );
        if resolved
            .as_deref()
            .is_some_and(|key| key.starts_with("pg_temp."))
        {
            return resolved;
        }
        self.known_visible.get(name).cloned().or(resolved)
    }
}

/// Number of this file's schema statements that run before a write on `line`.
pub(super) fn events_before(file: &SqlSchemaFileFacts, line: usize, column: usize) -> usize {
    file.table_events
        .iter()
        .filter(|event| event.precedes_write(line, column))
        .count()
}

/// Catalogs keyed by `events_before` for every distinct write position in one migration.
pub(super) fn snapshots(
    schema: &[&SqlSchemaFileFacts],
    file: &SqlSchemaFileFacts,
    statements: &[SqlStatementFileFacts],
    opts: &CompiledOptions,
    baseline: &LiveTables<'_>,
) -> BTreeMap<usize, Catalogs> {
    let mut out = BTreeMap::new();
    for (line, column) in statements.iter().flat_map(|statement| {
        statement
            .writes
            .iter()
            .map(|write| (write.line, write.column))
    }) {
        out.entry(events_before(file, line, column))
            .or_insert_with(|| {
                let tables = super::super::catalog::tables_before(
                    schema, &file.path, line, column, baseline,
                );
                Catalogs::build(&tables, opts)
            });
    }
    out
}
