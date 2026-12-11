use super::{build, load, CatalogCoverage, SchemaCatalog};
use anyhow::Result;
use coverage::{static_snapshot, withhold_index_state};
use no_mistakes_postgres_sql::SchemaState;
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::collections::BTreeSet;
use std::path::Path;

mod columns;
mod constraints;
mod coverage;
mod coverage_state;
mod drops;
mod indexes;
mod merge;
mod model;
mod objects;
mod partitions;
mod queries;
mod shape;
mod skip;
pub use shape::migration_shape_projection;
mod table;
mod triggers;

pub use model::{CatalogConflict, CatalogSupplement, CatalogTreatment};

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
            snapshot.set_projected_coverage(coverage::level(&self.skip_complete_categories));
            skipped
        } else {
            Default::default()
        };
        let mut locations = self.locations.clone();
        locations.record_migration_indexes(&snapshot);
        let mut catalog = build::from_snapshot(&self.reference, snapshot)?;
        catalog.locations = locations;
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
        snapshot.set_projected_coverage(coverage::level(&self.observed_complete_categories));
        let mut locations = self.locations.clone();
        locations.record_migration_indexes(&snapshot);
        Some(
            build::from_snapshot(&self.reference, snapshot).map(|mut catalog| {
                catalog.locations = locations;
                catalog.skipped = skipped;
                self.record_unobserved_index_tables(&mut catalog, &self.database_index_tables);
                catalog
            }),
        )
    }
}

pub fn static_projection(state: &SchemaState, schema: Option<&str>) -> Result<SchemaCatalog> {
    let snapshot = static_snapshot(state, schema);
    let mut locations = super::locations::CatalogLocations::default();
    locations.record_migration_indexes(&snapshot);
    let mut catalog = build::from_snapshot("<static-schema>", snapshot)?;
    catalog.locations = locations;
    catalog
        .locations
        .record_schema_locations(state, schema, true);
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
mod object_tests;
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
mod reconciliation_conditional_partition_tests;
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
mod reconciliation_partition_rename_tests;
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
