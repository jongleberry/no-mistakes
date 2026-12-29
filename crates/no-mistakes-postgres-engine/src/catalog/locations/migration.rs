use super::{CatalogLocations, CatalogObjectRef, SchemaProvenance};
use crate::catalog::from_state::{format_relation_key, function_key};
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaRelation, SchemaState};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub(super) struct MigrationLocations {
    view_index_gaps: BTreeMap<String, (String, usize)>,
    columns: BTreeMap<String, BTreeMap<String, SchemaProvenance>>,
    indexes: BTreeMap<String, BTreeMap<String, SchemaProvenance>>,
}

impl CatalogLocations {
    pub(in crate::catalog) fn record_schema_locations(
        &mut self,
        state: &SchemaState,
        schema: Option<&str>,
        migration_only: bool,
    ) {
        self.migration_files = state.migration_order.iter().cloned().collect();
        let mut migration = migration_only.then(MigrationLocations::default);
        for ((owner, name), relation) in &state.relations {
            if relation.temporary || schema.is_some_and(|schema| owner != schema) {
                continue;
            }
            let key = format_relation_key(owner, name, schema);
            for column in &relation.columns {
                if column.data_type == "boolean" && column.type_uncertainty.is_none() {
                    let since = column
                        .last_binding_change
                        .as_deref()
                        .unwrap_or(&column.provenance);
                    self.boolean_since
                        .entry(key.clone())
                        .or_default()
                        .insert(column.name.clone(), since.clone());
                }
            }
            if let Some(locations) = &mut migration {
                locations.record(&key, relation);
            }
            if !relation.coverage.columns.is_proven() {
                self.unknown_columns.insert(key.clone());
                self.record_generated_columns(key.clone(), relation);
            }
            if !relation.coverage.triggers.is_proven() {
                self.unknown_triggers.insert(key.clone());
            }
            if let Some(gap) = relation
                .view
                .as_ref()
                .and_then(|view| view.definition_gap())
            {
                self.view_definition_gaps.insert(key.clone(), gap);
            }
            self.migration_relations
                .insert(key, (relation.kind, relation.provenance.clone()));
        }
        for (key, function) in &state.functions {
            if function.has_proven_definition() && schema.is_none_or(|schema| key.schema == schema)
            {
                self.object_locations.insert(
                    CatalogObjectRef::Function(function_key(key, function, schema)),
                    function.provenance.clone(),
                );
            }
        }
        self.migration = migration;
    }
}

impl MigrationLocations {
    fn record(&mut self, name: &str, relation: &SchemaRelation) {
        if relation.view.is_some() {
            if let no_mistakes_postgres_sql::CategoryCoverage::Unknown { file, line, .. } =
                &relation.coverage.indexes
            {
                self.view_index_gaps
                    .insert(name.to_owned(), (file.clone(), *line));
            }
        }
        self.columns.insert(
            name.to_owned(),
            relation
                .columns
                .iter()
                .map(|column| (column.name.clone(), column.provenance.clone()))
                .collect(),
        );
        self.indexes.insert(
            name.to_owned(),
            relation
                .indexes
                .values()
                .map(|index| (pg_quote_ident(&index.name), index.provenance.clone()))
                .collect(),
        );
    }
}

impl crate::catalog::SchemaCatalog {
    pub fn migration_view_index_gap(&self, name: &str) -> Option<(&str, usize)> {
        let (file, line) = self
            .locations
            .migration
            .as_ref()?
            .view_index_gaps
            .get(name)?;
        Some((file, *line))
    }

    pub fn migration_view_definition_gap(&self, name: &str) -> Option<&str> {
        self.locations
            .view_definition_gaps
            .get(name)
            .map(String::as_str)
    }

    pub fn schema_finding(
        &self,
        rule_id: &str,
        fallback: &str,
        object: &CatalogObjectRef,
        text: &str,
    ) -> no_mistakes_rule_kernel::finding::RuleFinding {
        let location = self.migration_location(object);
        let path = location.map_or(fallback, |site| site.file.as_str());
        let mut finding = crate::catalog::catalog_finding(rule_id, path, object, text);
        if let Some(site) = location {
            finding.line = site.line;
        }
        finding
    }

    /// A replayed query can only rely on a boolean type already established
    /// at its location. Same-line statements have no reliable relative order.
    pub fn boolean_type_applies(&self, file: &str, line: usize, table: &str, column: &str) -> bool {
        use no_mistakes_postgres_sql::migration_order::cmp_sql_rel;
        if !self.replayed_file(file) {
            return true;
        }
        self.locations
            .boolean_since
            .get(table)
            .and_then(|columns| columns.get(column))
            .is_some_and(|site| {
                cmp_sql_rel(&site.file, file)
                    .then(site.line.cmp(&line))
                    .is_lt()
            })
    }

    pub fn replayed_file(&self, file: &str) -> bool {
        self.locations.migration_files.contains(file)
    }

    pub fn is_migration_only(&self) -> bool {
        self.locations.migration.is_some()
    }

    pub fn migration_table_location(&self, table: &str) -> Option<&SchemaProvenance> {
        self.locations.migration.as_ref()?;
        self.locations
            .migration_relations
            .get(table)
            .map(|(_, site)| site)
    }

    pub fn migration_column_location(
        &self,
        table: &str,
        column: &str,
    ) -> Option<&SchemaProvenance> {
        self.locations
            .migration
            .as_ref()?
            .columns
            .get(table)?
            .get(column)
    }

    pub fn migration_index_location(&self, table: &str, index: &str) -> Option<&SchemaProvenance> {
        self.locations
            .migration
            .as_ref()?
            .indexes
            .get(table)?
            .get(index)
    }
}
