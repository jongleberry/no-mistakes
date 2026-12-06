use super::from_state::{format_relation_key, snapshot_from_state};
use super::snapshot::Snapshot;
use super::{build, load, CatalogCoverage, SchemaCatalog};
use anyhow::Result;
use no_mistakes_postgres_sql::{OpaqueSchemaStatement, SchemaCoverageCategory, SchemaState};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod columns;
mod constraints;
mod coverage;
mod drops;
mod indexes;
mod merge;
mod partitions;
mod skip;
mod table;
mod triggers;

#[derive(Debug, PartialEq, Eq)]
pub struct CatalogConflict {
    pub object: String,
    pub relation: String,
    pub category: Option<SchemaCoverageCategory>,
    pub migration: no_mistakes_postgres_sql::SchemaProvenance,
    pub field: &'static str,
    pub migration_value: serde_json::Value,
    pub catalog_value: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogTreatment {
    Sql,
    Database,
    Skip,
}

pub struct CatalogSupplement {
    pub conflicts: Vec<CatalogConflict>,
    reference: String,
    sql: Snapshot,
    database_conflicts: Snapshot,
    skipped_objects: skip::SkippedObjects,
    resolved: BTreeMap<(String, String), BTreeSet<SchemaCoverageCategory>>,
    locations: super::locations::CatalogLocations,
    complete_categories: BTreeSet<SchemaCoverageCategory>,
    database_complete_categories: BTreeSet<SchemaCoverageCategory>,
    database_index_tables: BTreeSet<String>,
    complete_database_projection_index_state: bool,
}

impl CatalogSupplement {
    pub fn project(&self, treatment: CatalogTreatment) -> Result<SchemaCatalog> {
        let mut snapshot = match treatment {
            CatalogTreatment::Sql | CatalogTreatment::Skip => self.sql.clone(),
            CatalogTreatment::Database => self.database_conflicts.clone(),
        };
        if treatment == CatalogTreatment::Skip {
            self.skipped_objects.apply(&mut snapshot);
        }
        let mut catalog = build::from_snapshot(&self.reference, snapshot)?;
        catalog.locations = self.locations.clone();
        Ok(catalog)
    }

    pub fn has_complete_category(&self, category: SchemaCoverageCategory) -> bool {
        self.complete_categories.contains(&category)
    }

    pub fn has_complete_database_category(&self, category: SchemaCoverageCategory) -> bool {
        self.database_complete_categories.contains(&category)
    }

    pub fn has_complete_database_index_state(&self) -> bool {
        self.sql
            .tables
            .keys()
            .all(|key| self.database_index_tables.contains(key))
    }

    pub fn has_complete_database_projection_index_state(&self) -> bool {
        self.complete_database_projection_index_state
    }

    pub fn has_database_index_state(&self, relation: &str) -> bool {
        let (schema, name) = super::names::split_name(relation);
        if let (Some(requested), Some(scope)) = (&schema, &self.sql.schema) {
            if requested != scope {
                return false;
            }
        }
        let key = schema.as_deref().map_or_else(
            || relation.to_owned(),
            |schema| format_relation_key(schema, &name, self.sql.schema.as_deref()),
        );
        self.database_index_tables.contains(&key)
    }

    pub fn resolves_statement(&self, statement: &OpaqueSchemaStatement) -> bool {
        statement.target.as_ref().is_some_and(|target| {
            self.resolved.get(target).is_some_and(|categories| {
                statement
                    .categories
                    .iter()
                    .all(|category| categories.contains(category))
            })
        })
    }
}

pub fn static_projection(state: &SchemaState, schema: Option<&str>) -> Result<SchemaCatalog> {
    build::from_snapshot("<static-schema>", static_snapshot(state, schema))
}

fn static_snapshot(state: &SchemaState, schema: Option<&str>) -> Snapshot {
    let mut snapshot = snapshot_from_state(state, schema);
    for table in snapshot.tables.values_mut() {
        for index in table.indexes.values_mut() {
            withhold_index_state(index);
        }
    }
    snapshot
}

fn withhold_index_state(index: &mut super::snapshot::SnapshotIndex) {
    index.valid = false;
    index.ready = false;
    index.live = Some(false);
}

pub fn supplement_from_file(
    state: &SchemaState,
    schema: Option<&str>,
    root: &Path,
    raw_path: &str,
    sources: &dyn SourceAccess,
) -> Result<CatalogSupplement> {
    let (path, source, locations) = load::read_snapshot(root, raw_path, sources)?;
    let observed_schema = source.schema.clone();
    merge::merge(
        state,
        schema.or(observed_schema.as_deref()),
        path.display().to_string(),
        source,
        locations,
    )
}

pub enum SavedCatalogProjection {
    Standalone(Box<SchemaCatalog>),
    Supplement(Box<CatalogSupplement>),
}

/// Load ordering evidence directly and reconcile complete catalogs with migration evidence.
pub fn load_saved_projection(
    state: &SchemaState,
    schema: Option<&str>,
    root: &Path,
    raw_path: &str,
    sources: &dyn SourceAccess,
) -> Result<SavedCatalogProjection> {
    let (path, source, locations) = load::read_snapshot(root, raw_path, sources)?;
    let reference = path.display().to_string();
    if source.coverage == CatalogCoverage::Ordering
        || (state.relations.is_empty()
            && state.dropped_tables.is_empty()
            && state.opaque_statements.is_empty())
    {
        let mut catalog = build::from_snapshot(&reference, source)?;
        catalog.locations = locations;
        return Ok(SavedCatalogProjection::Standalone(Box::new(catalog)));
    }
    let observed_schema = source.schema.clone();
    let supplement = merge::merge(
        state,
        schema.or(observed_schema.as_deref()),
        reference,
        source,
        locations,
    )?;
    Ok(SavedCatalogProjection::Supplement(Box::new(supplement)))
}

pub fn supplement_from_value(
    state: &SchemaState,
    schema: Option<&str>,
    value: serde_json::Value,
) -> Result<CatalogSupplement> {
    let reference = "<database>";
    let source = load::parse_snapshot(reference, value, false)?;
    merge::merge(state, schema, reference.into(), source, Default::default())
}
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
mod reconciliation_tests;
#[cfg(test)]
mod tests;
