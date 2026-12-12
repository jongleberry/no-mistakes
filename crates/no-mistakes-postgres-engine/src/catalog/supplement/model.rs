use super::super::snapshot::Snapshot;
use super::skip;
use no_mistakes_postgres_sql::SchemaCoverageCategory;
use std::collections::{BTreeMap, BTreeSet};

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
    pub(super) reference: String,
    pub(super) sql: Snapshot,
    pub(super) database_conflicts: Snapshot,
    pub(super) skipped_objects: skip::SkippedObjects,
    pub(super) resolved: BTreeMap<(String, String), BTreeSet<SchemaCoverageCategory>>,
    pub(super) confirmed_absent_tables: BTreeSet<(String, String)>,
    pub(super) observed_untargeted: BTreeSet<SchemaCoverageCategory>,
    pub(super) locations: super::super::locations::CatalogLocations,
    pub(super) complete_categories: BTreeSet<SchemaCoverageCategory>,
    pub(super) observed_complete_categories: BTreeSet<SchemaCoverageCategory>,
    pub(super) skip_complete_categories: BTreeSet<SchemaCoverageCategory>,
    pub(super) uncatalogued_tables: BTreeSet<String>,
    pub(super) database_complete_categories: BTreeSet<SchemaCoverageCategory>,
    pub(super) database_index_tables: BTreeSet<String>,
    pub(super) observed_index_tables: BTreeSet<String>,
    pub(super) complete_database_projection_index_state: bool,
    /// Function keys of the merged projection indexed by canonical identity
    /// (types only, no argument names), since the catalog generator spells
    /// keys with declared argument names while replay uses types only.
    pub(super) canonical_functions: BTreeMap<String, Vec<String>>,
}

impl CatalogSupplement {
    pub fn current_database(&self) -> Option<&str> {
        self.sql.current_database.as_deref()
    }
}
