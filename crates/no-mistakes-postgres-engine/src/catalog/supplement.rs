use super::snapshot::Snapshot;
use super::{build, load, CatalogCoverage, SchemaCatalog};
use anyhow::Result;
use coverage::{static_snapshot, withhold_index_state};
use no_mistakes_postgres_sql::{SchemaCoverageCategory, SchemaState};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod columns;
mod constraints;
mod coverage;
mod coverage_state;
mod drops;
mod indexes;
mod merge;
mod objects;
mod partitions;
mod queries;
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
    observed_untargeted: BTreeSet<SchemaCoverageCategory>,
    locations: super::locations::CatalogLocations,
    complete_categories: BTreeSet<SchemaCoverageCategory>,
    observed_complete_categories: BTreeSet<SchemaCoverageCategory>,
    skip_complete_categories: BTreeSet<SchemaCoverageCategory>,
    uncatalogued_tables: BTreeSet<String>,
    database_complete_categories: BTreeSet<SchemaCoverageCategory>,
    database_index_tables: BTreeSet<String>,
    observed_index_tables: BTreeSet<String>,
    complete_database_projection_index_state: bool,
}

impl CatalogSupplement {
    fn record_unobserved_index_tables(
        &self,
        catalog: &mut SchemaCatalog,
        observed: &BTreeSet<String>,
    ) {
        catalog.unobserved_index_tables = self
            .sql
            .tables
            .iter()
            .filter(|(name, _)| {
                !observed.contains(*name)
                    || catalog
                        .skipped
                        .tables
                        .contains(&super::names::normalize_table_name(name))
            })
            .map(|(name, table)| (name.clone(), table.indexes.keys().cloned().collect()))
            .collect();
    }

    pub fn project(&self, treatment: CatalogTreatment) -> Result<SchemaCatalog> {
        let mut snapshot = match treatment {
            CatalogTreatment::Sql | CatalogTreatment::Skip => self.sql.clone(),
            CatalogTreatment::Database => self.database_conflicts.clone(),
        };
        let skipped = if treatment == CatalogTreatment::Skip {
            let skipped = self.skipped_objects.apply(&mut snapshot);
            snapshot.coverage = coverage::level(&self.skip_complete_categories);
            skipped
        } else {
            Default::default()
        };
        let mut catalog = build::from_snapshot(&self.reference, snapshot)?;
        catalog.locations = self.locations.clone();
        catalog.skipped = skipped;
        let observed = match treatment {
            CatalogTreatment::Sql | CatalogTreatment::Skip => &self.database_index_tables,
            CatalogTreatment::Database => &self.observed_index_tables,
        };
        self.record_unobserved_index_tables(&mut catalog, observed);
        Ok(catalog)
    }

    pub fn project_observed(&self) -> Option<Result<SchemaCatalog>> {
        if self.uncatalogued_tables.is_empty() {
            return None;
        }
        let mut snapshot = self.sql.clone();
        let skipped = skip::SkippedObjects::from_tables(self.uncatalogued_tables.clone())
            .apply(&mut snapshot);
        snapshot.coverage = coverage::level(&self.observed_complete_categories);
        Some(
            build::from_snapshot(&self.reference, snapshot).map(|mut catalog| {
                catalog.locations = self.locations.clone();
                catalog.skipped = skipped;
                self.record_unobserved_index_tables(&mut catalog, &self.database_index_tables);
                catalog
            }),
        )
    }
}

pub fn static_projection(state: &SchemaState, schema: Option<&str>) -> Result<SchemaCatalog> {
    let mut catalog = build::from_snapshot("<static-schema>", static_snapshot(state, schema))?;
    catalog.record_migration_locations(state);
    Ok(catalog)
}

pub fn supplement_from_file(
    state: &SchemaState,
    schema: Option<&str>,
    root: &Path,
    raw_path: &str,
    sources: &dyn SourceAccess,
) -> Result<CatalogSupplement> {
    let (path, source, locations) = load::read_snapshot(root, raw_path, sources)?;
    merge::merge(state, schema, path.display().to_string(), source, locations)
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
            && state.opaque_statements.is_empty()
            && state.functions.is_empty()
            && state.enums.is_empty()
            && state.sequences.is_empty())
    {
        let mut catalog = build::from_snapshot(&reference, source)?;
        catalog.locations = locations;
        return Ok(SavedCatalogProjection::Standalone(Box::new(catalog)));
    }
    let supplement = merge::merge(state, schema, reference, source, locations)?;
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
mod generated_drift_tests;
#[cfg(test)]
mod index_drift_tests;
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
mod reconciliation_function_binding_tests;
#[cfg(test)]
mod reconciliation_function_overload_tests;
#[cfg(test)]
mod reconciliation_function_tests;
#[cfg(test)]
mod reconciliation_function_type_tests;
#[cfg(test)]
mod reconciliation_index_tests;
#[cfg(test)]
mod reconciliation_object_drift_tests;
#[cfg(test)]
mod reconciliation_object_support;
#[cfg(test)]
mod reconciliation_object_tests;
#[cfg(test)]
mod reconciliation_tests;
#[cfg(test)]
mod reconciliation_view_order_tests;
#[cfg(test)]
mod reconciliation_view_projection_tests;
#[cfg(test)]
mod reconciliation_view_scope_tests;
#[cfg(test)]
mod reconciliation_view_shape_tests;
#[cfg(test)]
mod reconciliation_view_tests;
#[cfg(test)]
mod tests;
