use super::{CatalogLocations, CatalogObjectRef, SchemaProvenance};
use crate::catalog::from_state::{format_relation_key, function_key};
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaRelation, SchemaState};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub(super) struct MigrationLocations {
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
            if let Some(locations) = &mut migration {
                locations.record(&key, relation);
            }
            if !relation.coverage.columns.is_proven() {
                self.unknown_columns.insert(key.clone());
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

    /// A final schema cannot prove column types at earlier statements in these files.
    pub fn replayed_file(&self, relative_path: &str) -> bool {
        self.locations.migration_files.contains(relative_path)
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
