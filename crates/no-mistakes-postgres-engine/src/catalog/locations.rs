use super::CatalogObjectRef;
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaProvenance, SchemaState};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub(super) struct CatalogLocations {
    pub(super) object_locations:
        BTreeMap<super::CatalogObjectRef, no_mistakes_postgres_sql::SchemaProvenance>,
    pub(super) from_migrations: bool,
    pub(super) indexed_columns: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub(super) unique_indexed_columns: BTreeMap<String, std::collections::BTreeSet<String>>,
    migration_view_indexes: BTreeMap<String, std::collections::BTreeSet<String>>,
    pub(super) unknown_columns: std::collections::BTreeSet<String>,
    pub(super) unknown_triggers: std::collections::BTreeSet<String>,
    pub(super) views: BTreeMap<String, usize>,
    pub(super) tables: BTreeMap<String, usize>,
    pub(super) columns: BTreeMap<(String, String), usize>,
    migration: Option<MigrationLocations>,
}

#[derive(Debug, Clone, Default)]
struct MigrationLocations {
    tables: BTreeMap<String, SchemaProvenance>,
    columns: BTreeMap<String, BTreeMap<String, SchemaProvenance>>,
    indexes: BTreeMap<String, BTreeMap<String, SchemaProvenance>>,
}

impl CatalogLocations {
    pub(super) fn record_migration_indexes(&mut self, snapshot: &super::snapshot::Snapshot) {
        for (table, definition) in &snapshot.tables {
            for index in definition
                .indexes
                .values()
                .filter(|index| index.migration_index_proof)
            {
                let Some(column) = index.keys.first().and_then(|key| key.column.as_ref()) else {
                    continue;
                };
                self.indexed_columns
                    .entry(table.clone())
                    .or_default()
                    .insert(column.clone());
                if index.unique && index.immediate == Some(true) {
                    self.unique_indexed_columns
                        .entry(table.clone())
                        .or_default()
                        .insert(column.clone());
                }
            }
        }
        for (name, view) in &snapshot.views {
            let proven = view
                .indexes
                .iter()
                .flatten()
                .filter(|(_, index)| index.migration_index_proof)
                .map(|(name, _)| name.clone())
                .collect::<std::collections::BTreeSet<_>>();
            if !proven.is_empty() {
                self.migration_view_indexes.insert(name.clone(), proven);
            }
        }
    }
}

pub(super) fn catalog_locations(
    value: &jsonc_parser::ast::Value<'_>,
    source: &str,
) -> CatalogLocations {
    let object = |key| {
        value
            .as_object()
            .and_then(|snapshot| snapshot.get(key))
            .and_then(|property| property.value.as_object())
    };
    let line_starts = source
        .bytes()
        .enumerate()
        .filter_map(|(index, byte)| (byte == b'\n').then_some(index + 1))
        .collect::<Vec<_>>();
    let mut locations = CatalogLocations::default();
    for table in object("tables")
        .into_iter()
        .flat_map(|tables| &tables.properties)
    {
        let table_name = table.name.as_str().to_string();
        let table_line = line_starts.partition_point(|start| *start <= table.range.start) + 1;
        locations.tables.insert(table_name.clone(), table_line);
        let Some(columns) = table
            .value
            .as_object()
            .and_then(|value| value.get("columns"))
            .and_then(|columns| columns.value.as_object())
        else {
            continue;
        };
        for column in &columns.properties {
            let line = line_starts.partition_point(|start| *start <= column.range.start) + 1;
            locations
                .columns
                .insert((table_name.clone(), column.name.as_str().to_string()), line);
        }
    }
    if let Some(views) = object("views") {
        for view in &views.properties {
            let line = line_starts.partition_point(|start| *start <= view.range.start) + 1;
            locations.views.insert(view.name.as_str().to_string(), line);
        }
    }
    locations
}
impl super::SchemaCatalog {
    pub(super) fn record_migration_locations(&mut self, state: &SchemaState) {
        let selected = self.schema.as_deref();
        let mut locations = MigrationLocations::default();
        for ((schema, name), relation) in &state.relations {
            if relation.temporary || selected.is_some_and(|selected| selected != schema) {
                continue;
            }
            let name = super::from_state::format_relation_key(schema, name, selected);
            locations
                .tables
                .insert(name.clone(), relation.provenance.clone());
            locations.columns.insert(
                name.clone(),
                relation
                    .columns
                    .iter()
                    .map(|column| (column.name.clone(), column.provenance.clone()))
                    .collect(),
            );
            locations.indexes.insert(
                name,
                relation
                    .indexes
                    .values()
                    .map(|index| (pg_quote_ident(&index.name), index.provenance.clone()))
                    .collect(),
            );
        }
        self.locations.migration = Some(locations);
    }

    pub fn is_migration_only(&self) -> bool {
        self.locations.migration.is_some()
    }

    pub fn migration_table_location(&self, table: &str) -> Option<&SchemaProvenance> {
        self.locations.migration.as_ref()?.tables.get(table)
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

    pub fn table_line(&self, table: &str) -> usize {
        self.locations.tables.get(table).copied().unwrap_or(1)
    }

    pub fn column_line(&self, table: &str, column: &str) -> usize {
        self.locations
            .columns
            .get(&(table.to_string(), column.to_string()))
            .copied()
            .unwrap_or(1)
    }
}

impl super::SchemaCatalog {
    /// Proven migration location for a projected object, when available.
    pub fn migration_location(
        &self,
        object: &super::CatalogObjectRef,
    ) -> Option<&no_mistakes_postgres_sql::SchemaProvenance> {
        self.locations.object_locations.get(object)
    }

    pub fn from_migrations(&self) -> bool {
        self.locations.from_migrations
    }
}

impl super::SchemaCatalog {
    pub fn schema_finding(
        &self,
        rule_id: &str,
        fallback: &str,
        object: &CatalogObjectRef,
        text: &str,
    ) -> no_mistakes_rule_kernel::finding::RuleFinding {
        let location = self.migration_location(object);
        let path = location.map_or(fallback, |site| site.file.as_str());
        let mut finding = super::catalog_finding(rule_id, path, object, text);
        if let Some(site) = location {
            finding.line = site.line;
        }
        finding
    }
}

impl super::SchemaCatalog {
    pub fn has_column_inventory(&self, table: &str) -> bool {
        !self.locations.unknown_columns.contains(table)
    }

    pub fn has_trigger_inventory(&self, table: &str) -> bool {
        !self.locations.unknown_triggers.contains(table)
    }
}

impl super::SchemaCatalog {
    /// Whether replay proves this materialized-view index was installed.
    pub fn migration_view_index_usable(&self, view: &str, index: &str) -> bool {
        self.locations
            .migration_view_indexes
            .get(view)
            .is_some_and(|indexes| indexes.contains(index))
    }

    pub(crate) fn migration_index_covers(&self, table: &str, column: &str, unique: bool) -> bool {
        let columns = if unique {
            &self.locations.unique_indexed_columns
        } else {
            &self.locations.indexed_columns
        };
        columns
            .get(table)
            .is_some_and(|columns| columns.contains(column))
    }
}
