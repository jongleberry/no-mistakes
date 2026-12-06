use super::super::catalog::LiveTables;
use super::CompiledOptions;
use crate::codebase::postgres::dml::{GeneratedTable, GeneratedTableColumns};
use crate::codebase::postgres::idents::{relation_suffix_key, resolve_relation_key};
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlStatementFileFacts, SqlWriteFact};

mod candidate;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Catalogs {
    pub(super) catalog: GeneratedTableColumns,
    pub(super) trigger: GeneratedTableColumns,
    pub(super) combined: GeneratedTableColumns,
    pub(super) known_tables: BTreeMap<String, bool>,
    pub(super) uncertain_tables: BTreeSet<String>,
    pub(super) known_visible: BTreeMap<String, String>,
    pub(super) search_path: Option<SqlCreationNamespace>,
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
            search_path: None,
        }
    }

    pub(super) fn known_complete(&self, name: &str) -> bool {
        self.relation_key(name)
            .and_then(|key| self.known_tables.get(&key))
            == Some(&true)
    }

    pub(super) fn uncertain_creation(&self, name: &str) -> bool {
        if let Some(path) = self.write_search_path(name) {
            return self
                .scoped_target(name, path)
                .is_some_and(|key| self.uncertain_tables.contains(&key))
                || (matches!(
                    path,
                    SqlCreationNamespace::Ordered(_) | SqlCreationNamespace::Unresolved
                ) && self.uncertain_tables.contains(name));
        }
        self.relation_key(name)
            .is_some_and(|key| self.uncertain_tables.contains(&key))
    }

    pub(super) fn metadata<'a>(
        &self,
        catalog: &'a GeneratedTableColumns,
        name: &str,
    ) -> Option<&'a GeneratedTable> {
        if let Some(path) = self.write_search_path(name) {
            return self
                .scoped_target(name, path)
                .and_then(|key| catalog.get_exact(&key));
        }
        catalog.get(name)
    }

    pub(super) fn uncertain_write_target(
        &self,
        catalog: &GeneratedTableColumns,
        write: &SqlWriteFact,
    ) -> bool {
        let Some(path) = self.write_search_path(&write.table) else {
            return false;
        };
        match self.scoped_target(&write.table, path) {
            None => catalog.any_candidate(&write.table, |candidate| {
                candidate::may_write(write, candidate)
            }),
            Some(key) if !self.known_tables.contains_key(&key) => catalog
                .get_exact(&write.table)
                .is_some_and(|candidate| candidate::may_write(write, candidate)),
            Some(_) => false,
        }
    }

    fn write_search_path(&self, name: &str) -> Option<&SqlCreationNamespace> {
        self.search_path
            .as_ref()
            .filter(|path| {
                !matches!(path, SqlCreationNamespace::Ambient) && relation_suffix_key(name) == name
            })
    }

    pub(super) fn scoped_target(&self, name: &str, path: &SqlCreationNamespace) -> Option<String> {
        SqlCreationNamespace::mutation_key(Some(path), name, None, |key| {
            self.known_tables.contains_key(key)
        })
        .map(std::borrow::Cow::into_owned)
    }

    fn relation_key(&self, name: &str) -> Option<String> {
        if let Some(path) = self.write_search_path(name) {
            return self.scoped_target(name, path);
        }
        let resolved = resolve_relation_key(self.known_tables.keys().map(String::as_str), name);
        if resolved
            .as_deref()
            .is_some_and(|key| key.starts_with("pg_temp."))
        {
            return resolved;
        }
        self.known_visible.get(name).cloned().or(resolved)
    }
}

type SnapshotKey = (usize, Option<(usize, usize)>);

pub(super) fn snapshot_key(file: &SqlSchemaFileFacts, line: usize, column: usize) -> SnapshotKey {
    let events = file
        .table_events
        .iter()
        .filter(|event| event.precedes_write(line, column))
        .count();
    let path_change = file.search_path_changes.range(..(line, column)).next_back();
    (events, path_change.map(|(position, _)| *position))
}

pub(super) fn has_history(file: &SqlSchemaFileFacts) -> bool {
    !file.table_events.is_empty() || !file.search_path_changes.is_empty()
}

/// Catalogs for each distinct schema and search path seen by a migration write.
pub(super) fn snapshots(
    schema: &[&SqlSchemaFileFacts],
    file: &SqlSchemaFileFacts,
    statements: &[SqlStatementFileFacts],
    opts: &CompiledOptions,
    baseline: &LiveTables<'_>,
) -> BTreeMap<SnapshotKey, Catalogs> {
    let mut out = BTreeMap::new();
    for (line, column) in statements.iter().flat_map(|statement| {
        statement
            .writes
            .iter()
            .map(|write| (write.line, write.column))
    }) {
        let key = snapshot_key(file, line, column);
        out.entry(key).or_insert_with(|| {
            let tables =
                super::super::catalog::tables_before(schema, &file.path, line, column, baseline);
            let mut catalogs = Catalogs::build(&tables, opts);
            catalogs.search_path = key.1.map(|position| {
                let path = &file.search_path_changes[&position];
                path.schema(tables.namespace.as_deref()).map_or_else(
                    || path.clone(),
                    |schema| SqlCreationNamespace::Single(schema.to_owned()),
                )
            });
            catalogs
        });
    }
    out
}
