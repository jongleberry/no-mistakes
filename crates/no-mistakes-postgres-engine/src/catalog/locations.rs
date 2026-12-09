use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaProvenance, SchemaState};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub(super) struct CatalogLocations {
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
